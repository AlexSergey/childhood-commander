//! A JSON or XML file as a tree: read, parsed and folded by the session's worker, with neither the lock nor a reader
//! held while it is parsed or folded.

use std::sync::Arc;

use commander_content::{FileKind, Finder, NoTree, TREE_NODES, TextEncoding, Tree};
use commander_core::{
    CancelToken, CommandError, CopyWhat, FindState, FindView, TextArg, TextPoint, TreeBody, TreeRow,
    VIEWER_LIMIT_VALUES, VIEWER_NOTE_GROWN, VIEWER_NOTE_NOT_JSON, VIEWER_NOTE_NOT_XML, VIEWER_NOTE_TOO_DEEP,
    ViewerBody, ViewerMode, ViewerPlace, core_text,
};

use super::copy::Copied;
use super::reader::ShownBytes;
use super::rows::{self, CELL_CHARS, NotShown, SearchFrom, Work, above, copied, cut, row_at, rows_about, search_rows};
use super::session::{Session, Start};
use super::text::Marker;
use super::worker::{Taken, Unread, answer, change, note};
use crate::engine::Inner;

/// What a session knows of its file as a tree.
#[derive(Clone, Debug, Default)]
pub(super) struct Treed {
    /// `None` until it is read. The one that is folded otherwise takes its place: who holds it keeps what it shows.
    tree: Option<Arc<Tree>>,
    /// The branches to be opened, `true`, or folded, in turn. They outlive the mode.
    asked: Vec<(u32, bool)>,
    /// `TreeBody::folds`: another number whenever a row may be at another place.
    folds: u32,
    /// Whether it is folded otherwise than at first.
    is_folded: bool,
    /// The place of its rows and how many before it were wished for, as that of a table.
    pub(super) place: (ViewerPlace, u32),
}

/// What a file that is shown as a tree is read as.
#[derive(Clone, Copy)]
enum Format {
    Json,
    Xml,
}

impl Format {
    /// Of a file of `kind` that has a tree.
    fn of(kind: Option<FileKind>) -> Self {
        if kind == Some(FileKind::Xml) { Self::Xml } else { Self::Json }
    }
}

/// What the worker is to do next for the rows that are waited for.
enum Step {
    Read(TextEncoding, Format),
    Fold(Arc<Tree>, Vec<(u32, bool)>),
    Show { tree: Arc<Tree>, at: ViewerPlace, before: u32, marker: Option<Marker> },
}

impl Treed {
    /// Forgets the tree and what is folded of it: what is read next may be another one. The place stays, but one in a
    /// tree folded otherwise is none in the next.
    pub(super) fn forget(&mut self) {
        if self.tree.take().is_some() {
            self.folds = self.folds.wrapping_add(1);
        }
        self.asked.clear();
        if std::mem::take(&mut self.is_folded) {
            self.place = Default::default();
        }
    }

    /// The tree to search.
    pub(super) fn to_search(&self) -> Option<Arc<Tree>> {
        self.tree.clone()
    }

    /// The place of the node among those shown, or of the branch that hides it.
    pub(super) fn place_of(&self, node: u64) -> u32 {
        let node = u32::try_from(node).unwrap_or(u32::MAX);
        self.tree.as_ref().map_or(0, |tree| tree.nearest_place(node))
    }

    /// `what`, a whole value, as the file has it.
    pub(super) fn text_of(&self, what: CopyWhat) -> Copied {
        let CopyWhat::Node { node } = what else { return Copied::Nothing };
        self.tree.as_ref().and_then(|tree| tree.source(node)).map_or(Copied::Nothing, copied)
    }

    /// `tree`, folded otherwise, takes the place of the `before` it was made of; not that of another one.
    fn turn(&mut self, before: &Arc<Tree>, tree: Tree) -> bool {
        let is_of_it = self.tree.as_ref().is_some_and(|there| Arc::ptr_eq(there, before));
        if is_of_it {
            self.tree = Some(Arc::new(tree));
            self.folds = self.folds.wrapping_add(1);
            self.is_folded = true;
        }
        is_of_it
    }
}

/// The next node with a match from `from`, the one found last or, when nothing is found yet, the one at the place
/// shown: in the order of the file, folded or not. `tell` is told before each how much is behind, of `whole`.
pub(super) fn find(
    tree: &Tree,
    finder: &Finder,
    from: SearchFrom,
    back: bool,
    cancel: &CancelToken,
    mut tell: impl FnMut(u32, u32),
) -> Option<u32> {
    let from = match from {
        SearchFrom::Place(at) => SearchFrom::Place(ViewerPlace::Row { row: tree.node_at(row_at(tree.shown(), at)?)? }),
        found @ SearchFrom::Found(_) => found,
    };
    let total = tree.nodes();
    search_rows(
        total,
        from,
        back,
        cancel,
        |behind| tell(behind, total),
        |node| tree.texts(node, cancel).iter().any(|text| finder.is_in(text, &mut || !cancel.is_cancelled())),
    )
}

/// The rows about `at`.
fn body(tree: &Tree, at: ViewerPlace, before: u32, marker: Option<&Marker>) -> TreeBody {
    let total = tree.shown();
    let weight = |row: &Option<TreeRow>| {
        row.as_ref().map_or(0, |row| row.name.as_ref().map_or(0, String::len) + row.value.len())
    };
    let (first, rows) = rows_about(total, at, before, |place| sent(tree, place), weight);
    let mut rows: Vec<TreeRow> = rows.into_iter().flatten().collect();
    if let Some(marker) = marker {
        // The whole texts are looked through, also what is cut of them.
        let nodes: Vec<u32> = rows.iter().map(|row| row.node).collect();
        // Each is read only once it is its turn: the marks end when they cost too much.
        let texts = nodes.iter().map(|node| std::iter::once(*node).flat_map(|node| tree.texts(node, &marker.turn)));
        let matches = marker.rows_with(texts);
        rows.iter_mut().zip(matches).for_each(|(row, is_match)| row.marked = is_match);
    }
    TreeBody { first, rows, total, folds: 0, answers: 0, gone: 0, read: 0 }
}

/// The row at a place among those shown.
fn sent(tree: &Tree, place: u32) -> Option<TreeRow> {
    let number = tree.node_at(place)?;
    // One character more than is sent tells that there is more.
    let node = tree.node(number, CELL_CHARS + 1)?;
    Some(TreeRow {
        node: number,
        depth: node.depth,
        parent: node.parent.and_then(|parent| tree.place_of(parent)),
        at: node.place + 1,
        of: node.siblings,
        name: node.name.map(|name| cut(&name, CELL_CHARS)),
        value: cut(&node.value, CELL_CHARS),
        kind: node.kind,
        children: node.children,
        open: node.open,
        marked: false,
    })
}

impl Session {
    /// Has the worker open the branch `node` or fold it: the window stays where it is, and what is waited for by now is
    /// not gone to. It ends a search under way; what was found stays. Nothing while no tree is shown.
    pub(super) fn fold(&mut self, asked: u32, node: u32, open: bool) -> Result<(), CommandError> {
        let ViewerBody::Tree(TreeBody { first, .. }) = self.view.body else {
            self.heard(asked);
            return Ok(());
        };
        let treed = &mut self.file.treed;
        if treed.tree.as_ref().is_none_or(|tree| tree.is_open(node).is_none()) {
            return Err(CommandError::UnknownViewer);
        }
        treed.asked.push((node, open));
        if !matches!(treed.place.0, ViewerPlace::Start | ViewerPlace::Row { .. }) {
            // The end, or a part of all rows, is elsewhere once there are more or fewer of them.
            treed.place = (ViewerPlace::Row { row: first }, 0);
        }
        self.heard(asked);
        self.end_wish();
        self.leave_search();
        self.ask_rows();
        Ok(())
    }

    /// The rows waited for, and what is to be done for them; `None` once they are told, or none are waited for.
    fn next_step_of_tree(&mut self, turn: &CancelToken) -> Option<Step> {
        if self.view.mode != ViewerMode::Tree || !self.file.awaits_rows {
            return None;
        }
        let encoding = self.file.reads_as()?.encoding();
        let Treed { tree, asked, place: (at, before), .. } = &self.file.treed;
        let Some(tree) = tree.clone() else { return Some(Step::Read(encoding, Format::of(self.file.kind))) };
        if !asked.is_empty() {
            return Some(Step::Fold(tree, asked.clone()));
        }
        let (at, before) = (*at, *before);
        Some(Step::Show { tree, at, before, marker: self.marker(turn) })
    }

    /// Shows the rows of `tree` read about `at`; others are waited for when another place, or a fold, was asked for
    /// since.
    fn tell_tree(&mut self, mut body: TreeBody, at: ViewerPlace, before: u32, finder: Option<&Arc<Finder>>) {
        self.reached(at);
        let treed = &self.file.treed;
        body.folds = treed.folds;
        if treed.place == (at, before) && treed.asked.is_empty() {
            self.file.awaits_rows = false;
        }
        self.search.keep_node_marks(&mut body, finder);
        (body.gone, body.read) = self.numbers_told();
        self.view.body = ViewerBody::Tree(body);
        self.follow_found();
    }

    /// What was found is at another place once branches were folded or opened.
    fn follow_found(&mut self) {
        let Some(node) = self.search.found_at() else { return };
        let place = TextPoint { offset: self.file.treed.place_of(node).into(), column: 0 };
        if let Some(FindView { state: FindState::Found { offset, to, .. }, .. }) = &mut self.view.find {
            (*offset, *to) = (place.offset, place);
        }
    }
}

/// Shows the rows of the tree that the session waits for: the file is read and parsed once, then folded as it is asked,
/// and each is kept.
pub(super) fn show(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), Box<Unread>> {
    rows::show_by_steps((inner, start, taken), bytes, ViewerMode::Tree, Session::next_step_of_tree, take)
}

/// Does one step with no lock held, and gives what came of it to the session.
fn take(work: &Work<'_>, step: Step) -> Result<(), NotShown> {
    let Work { inner, start, taken, bytes, .. } = *work;
    match step {
        Step::Read(encoding, format) => {
            let tree = Arc::new(read(work, encoding, format)?);
            drop(change(inner, start, taken, |session| {
                session.file.treed.tree = Some(tree);
                if bytes.has_grown() {
                    note(session, core_text(VIEWER_NOTE_GROWN));
                }
            }));
        }
        Step::Fold(before, asked) => {
            let mut tree = Tree::clone(&before);
            for (node, open) in &asked {
                tree.fold(*node, *open);
            }
            // Left undone by another mode, they are done on the way back.
            drop(change(inner, start, taken, |session| {
                if session.file.treed.turn(&before, tree) {
                    session.file.treed.asked.drain(..asked.len());
                }
            }));
        }
        Step::Show { tree, at, before, marker } => {
            let body = body(&tree, at, before, marker.as_ref());
            answer(inner, start, taken, |session| {
                session.tell_tree(body, at, before, marker.as_ref().map(|marker| &marker.finder));
            });
        }
    }
    Ok(())
}

/// The file read whole, then parsed.
fn read(work: &Work<'_>, encoding: TextEncoding, format: Format) -> Result<Tree, NotShown> {
    let text = rows::text_of(work, encoding)?;
    let (tree, not_valid) = match format {
        Format::Json => (Tree::json(text, work.turn), VIEWER_NOTE_NOT_JSON),
        Format::Xml => (Tree::xml(text, work.turn), VIEWER_NOTE_NOT_XML),
    };
    tree.map_err(|error| match error {
        NoTree::Invalid { line } => NotShown::NotOne(core_text(not_valid).with("line", TextArg::Count(line))),
        NoTree::TooDeep => NotShown::NotOne(core_text(VIEWER_NOTE_TOO_DEEP)),
        NoTree::TooManyNodes => above(VIEWER_LIMIT_VALUES, TREE_NODES),
        NoTree::Cancelled => NotShown::Left,
    })
}

/// Opens every branch above the node that the search came to, before it is told: of 2 000 000 nodes that is no work for
/// the lock. Whoever takes the search away, or the tree, takes the answer away too.
pub(super) fn reveal_found(inner: &Inner, start: &Start, taken: &Taken) {
    let mut hidden = None;
    let taken = taken.for_mode(Some(ViewerMode::Tree));
    drop(change(inner, start, &taken, |session| {
        let node = session.search.to_reveal(session.file.stamp).and_then(|node| u32::try_from(node).ok());
        hidden = node.zip(session.file.treed.tree.clone()).filter(|(node, tree)| tree.place_of(*node).is_none());
    }));
    let Some((node, before)) = hidden else { return };
    let mut tree = Tree::clone(&before);
    tree.reveal(node);
    drop(change(inner, start, &taken, |session| {
        if session.search.to_reveal(session.file.stamp) == Some(node.into()) {
            session.file.treed.turn(&before, tree);
        }
    }));
}

#[cfg(test)]
mod tests {
    use commander_core::{FindHow, FindQuery, PanelId};
    use commander_testing::Node;

    use super::super::session::begin;
    use super::*;
    use crate::testing::engine_over_content;

    /// 0 the root, 1 its first branch, 2 what is in it, 3 the second one, 4 what is in that.
    const TWO: &str = r#"[["a"], ["b"]]"#;

    fn tree() -> Arc<Tree> {
        Arc::new(Tree::json(TWO.to_owned(), &CancelToken::new()).unwrap())
    }

    /// A session that shows the tree, whose rows were told.
    fn with_tree(check: impl FnOnce(&mut Session)) {
        let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
        let mut state = setup.engine.inner().state.lock_lenient();
        let at = state.panels.get(PanelId::Left).location().clone();
        let (mut session, _) = begin(&mut state, PanelId::Left, at, "a.json".to_owned()).unwrap();
        session.view.mode = ViewerMode::Tree;
        session.file.treed.tree = Some(tree());
        told(&mut session);
        check(&mut session);
    }

    /// The rows of the tree as it is by now are told.
    fn told(session: &mut Session) {
        let (at, before) = session.file.treed.place;
        let tree = session.file.treed.to_search().unwrap();
        session.tell_tree(body(&tree, at, before, None), at, before, None);
        session.say_answers();
    }

    fn answers(session: &Session) -> u32 {
        let ViewerBody::Tree(body) = &session.view.body else { unreachable!("it shows a tree") };
        body.answers
    }

    mod negative {
        use super::*;

        #[test]
        fn rows_read_before_a_fold_do_not_answer_it() {
            with_tree(|session| {
                session.fold(5, 1, true).unwrap();

                told(session);

                assert_eq!((answers(session), session.file.awaits_rows), (0, true));
            });
        }

        #[test]
        fn a_tree_that_was_forgotten_is_not_folded_into_the_next_one() {
            with_tree(|session| {
                let before = session.file.treed.to_search().unwrap();
                session.file.treed.forget();
                assert!(!session.file.treed.turn(&before, Tree::clone(&before)));
                session.file.treed.tree = Some(tree());

                assert!(!session.file.treed.turn(&before, Tree::clone(&before)));
            });
        }

        #[test]
        fn a_tree_that_was_forgotten_leaves_no_fold_and_no_place_of_it() {
            with_tree(|session| {
                let before = session.file.treed.to_search().unwrap();
                session.file.treed.place = (ViewerPlace::Row { row: 2 }, 0);
                assert!(session.file.treed.turn(&before, Tree::clone(&before)));
                session.fold(5, 1, true).unwrap();
                let folds = session.file.treed.folds;

                session.file.treed.forget();

                let Treed { tree, asked, place, .. } = &session.file.treed;
                assert_eq!((tree.is_none(), asked.len(), *place), (true, 0, (ViewerPlace::Start, 0)));
                assert_ne!(session.file.treed.folds, folds);
            });
        }

        #[test]
        fn a_fold_ends_the_search_under_way() {
            with_tree(|session| {
                let how = FindHow::Text;
                let query = FindQuery { text: "a".to_owned(), how, match_case: false, whole_words: false };
                session.find(5, &query, false);
                assert!(format!("{:?}", session.search).contains("asked: Some"));

                session.fold(6, 1, true).unwrap();

                assert!(format!("{:?}", session.search).contains("asked: None"));
            });
        }

        #[test]
        fn nothing_of_the_file_is_printed() {
            with_tree(|session| {
                let secret = r#"{"secret": "secret"}"#.to_owned();
                session.file.treed.tree = Some(Arc::new(Tree::json(secret, &CancelToken::new()).unwrap()));
                told(session);

                let printed = format!("{session:?}");

                assert!(printed.contains("nodes: 2") && !printed.contains("secret"), "{printed}");
            });
        }
    }
}
