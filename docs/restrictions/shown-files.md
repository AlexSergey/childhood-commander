# A shown file is untrusted

What the viewer shows may come from anywhere: a download, a mail, somebody's disk. It is input, never a part of the
app. The rules are those of the viewer (plan [013](../plans/013-viewer/00-design.md), "The view channel").

## The viewer only reads

- **Rule:** the viewer writes, renames and deletes nothing, runs nothing, and downloads nothing that was not asked for.
  What it does beside reading is the user's own press: a copy to the clipboard, an address given to the browser, the
  Quick Look panel, a mark in the panel.
- **Why:** the user looks at a file to know what it is, and nothing may happen to it by being looked at.
- **Enforced by:** the port `ContentSource` (`crates/core/src/content.rs`), whose functions all read, each file opened
  to read alone; `the_viewer_cases_hold` (`crates/e2e/tests/it/sandboxes.rs`) with its golden, where every case but the
  three that copy or move by a command of the panel ends in "tree unchanged".

## Nothing beside a shown file is fetched from the cloud

- **Rule:** what a document or a page names is given only when it and every folder on the way are on this Mac, in the
  full viewer and in the quick view; so are the picture loaded ahead and that of the quick view. The quick view reads no
  file that is in the cloud alone. What the user opened by F3 is fetched.
- **Why:** the user asked for one file. The content of a file must not decide what is downloaded.
- **Enforced by:** `InTheCloud::Refused` of `read_below`, which looks at each part before it opens it; the tests
  `a_refused_root_folder_or_file_is_not_found_before_it_is_opened` (`crates/system/src/content/below.rs`),
  `what_a_document_or_a_page_names_is_not_fetched_from_the_cloud`,
  `a_folder_in_the_cloud_is_not_listed_for_what_is_in_it` and
  `a_picture_that_left_for_the_cloud_is_not_fetched_for_the_quick_view_and_is_once_it_is_opened`
  (`crates/engine/tests/it/viewer_beside.rs`); for the quick view `a_file_in_the_cloud_is_not_read` and
  `a_folder_in_the_cloud_is_not_walked` (`crates/engine/src/viewer/quick/tests.rs`). No test can set the system's own
  mark of such a file: the real one is looked at by hand (`VW-12`). A file that leaves the Mac between the look and the
  open is fetched.

## The channel serves the shown file's own

- **Rule:** the window gets the bytes of a file only by an address of the scheme `view`, and only those of the picture
  shown and of the one after it, which is loaded ahead: a file on a disk, below its resolved folder, under its own name
  byte for byte, 128 MiB at most, whose bytes still say that it is such a picture. The address holds a token of its
  session, dead once the session ends or the file is read again. The token is no secret that protects the files: the
  folder, the refusals and the policy do.
- **Rule:** of a picture that macOS decoded the window gets the PNG made of it, by the address `p/0`, and nothing of the
  file itself. `p/` takes one number, in digits without a sign or a leading zero, and nothing after it.
- **Why:** the channel is a way from the web view to the disk. What it gives by mistake, a page could show or use.
- **Enforced by:** `crates/engine/src/viewer/channel.rs` and `read_below`, which follows no link; the tests there,
  among them `dots_are_refused_however_written`, `an_escaped_slash_is_refused`,
  `another_file_of_the_folder_is_refused_unread`, `a_file_that_became_a_link_is_refused`,
  `a_root_that_became_a_link_is_refused`, `a_closed_viewers_token_is_dead`, `a_picture_above_the_limit_is_refused`,
  `a_viewer_closed_during_the_read_gets_nothing`, `the_read_stops_when_its_viewer_ends`,
  `a_file_that_became_another_one_before_its_folder_was_resolved_is_looked_at_again`, `no_path_leads_outside`,
  `only_two_pictures_are_served_at_a_time`, `the_token_dies_when_the_viewer_closes_after_browsing`,
  `a_picture_that_was_not_made_is_refused`, `a_number_written_otherwise_is_refused` and
  `a_decoded_session_serves_no_file`.

- **Rule:** of an HTML file the window gets the page that `make_safe` wrote, kept in the session, and never the file as
  it is on the disk. Beside it the channel gives, of the files below its folder, pictures by the rule above and files
  named `.css`, as style sheets and 4 MiB at most. Another page is answered 404, or as a style sheet when it is named
  so. Nothing is served under `l/`, the numbers of the page's links. The page, its token and its channel are replaced
  and dropped as one.
- **Why:** the page is made safe once, for its token; a page that `make_safe` did not see must have no address.
- **Enforced by:** `From::Page` (`crates/engine/src/viewer/channel.rs`); `crates/engine/tests/it/viewer_html.rs`, among
  its tests `the_page_served_is_the_one_made_safe`, `another_page_of_the_folder_is_not_served`,
  `a_link_asked_of_the_channel_does_nothing`, `the_page_is_not_served_with_a_dead_token` and
  `a_page_read_again_has_a_new_token`.

## A page runs nothing and loads nothing from the web

- **Rule:** three barriers stand between a page and the app, and each is tested with the other two taken out, on the
  same hostile files, in both browsers of the tests:

  | Barrier                                                       | Holds alone                                                                               | Does not hold                                            | Its test (`app/ui/e2e/barriers.spec.ts`)                                                                                                       |
  | ------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
  | the frame's `sandbox`, empty (`app/ui/src/kit/page-frame.ts`) | scripts, forms, new windows, downloads, the window's own page left alone, `meta refresh`   | any request of the markup or of CSS, a click on a link   | `the frame alone runs no script`                                                                                                               |
  | the policy of the answer (`app/tauri/src/view_channel.rs`)    | scripts, every request, those of CSS too; by its own `sandbox` what the frame's one holds | a click on a link                                        | `the policy alone runs no script and asks nothing outside`, `the policy without its own sandbox still runs no script and loads nothing`        |
  | `make_safe` (`crates/html`)                                   | scripts, every request of the markup, forms, `meta refresh`, a click on a link to the web | what CSS asks for                                        | `make_safe alone runs no script and its markup asks nothing outside`                                                                           |

- **What is proved of windows, downloads and the window's own page**: three links of `hostile.html` do each of them
  where nothing holds them (the control), and none behind the empty `sandbox`, behind the policy with its own, or after
  `make_safe`. The policy without its `sandbox` holds none of the three. `a frame with … would let out what the empty
  one holds` shows that one word more in the `sandbox` would be seen. All this in both browsers, but for the download:
  WebKit shows none in a frame even without a barrier, so it is proved in Chromium alone.
- **CSS has one barrier against the network, the policy.** A style sheet of the folder is served as it is, so cleaning
  the page's own styles alone would promise what it does not keep.
- **An SVG shown as a picture never comes to `make_safe`.** Its scripts and addresses are held by the `<img>` it is
  drawn in and by the policy of its answer, which lets nothing load; `hostile.svg` is among the files of the tests. What
  it may cost to draw is bounded below.
- **A click has a wall of its own**, the app's `frame-src view:` (`the app's own frame-src stops a click that make_safe
  did not see`). It holds what goes to another place in the frame, not a new window or the window's own page.
- **Why:** a page is a program. One barrier with a hole must not be enough.
- **Enforced by**, beside the tests above: their control, `the control: without a barrier the scripts run and the
  requests go`, which shows that they can see both; `the_policy_of_a_page_is_the_fixture`, which holds the policy of
  those tests to the one that is sent; `the frame has every restriction` (`html-page.test.tsx`). `allow-same-origin` and
  `allow-scripts` are never added.

## A click in a page asks, and goes nowhere by itself

- **Rule:** the web view is never let go to what a link names. A click comes to the navigation hook as an address, and
  that is all that is known of it, so the hook does not know that a press brought it. It can do two things. `f/<path>`
  opens a file of the page's folder in the viewer, once its resolved path is found below that folder. `l/<n>` asks
  before the browser or the mail program gets the n-th address that `make_safe` took out of this very page; the question
  names it whole and its default is Cancel. `l/<n>` is asked of the hook alone: the channel serves nothing there, so a
  picture, a style or a frame's own load that names it does nothing.
- **Rule:** only the token of the page shown counts, and only addresses written as the engine writes them: another
  spelling is nothing or, below `f/`, a path that `read_address` reads. An address of the web that comes to the hook
  itself asks nothing. A page brings one question at a time, and none that waits behind it.
- **Why:** the page is untrusted, and what it can bring about without a press must be harmless.
- **Enforced by:** `read_click` and `navigate` (`crates/engine/src/viewer/links.rs`); the tests there, among them
  `a_number_that_make_safe_does_not_write_is_nothing`, `another_token_host_or_scheme_is_nothing`,
  `dots_below_the_files_lead_to_no_link_of_the_page` and `whatever_the_user_does_later_ends_a_click`; in
  `crates/engine/tests/it/viewer_html.rs` `a_link_of_another_token_does_nothing`,
  `a_link_of_the_page_before_a_reload_does_nothing`, `a_web_address_asked_by_a_frame_asks_nothing`,
  `a_hundred_navigations_ask_one_question` and `a_click_that_leaves_the_folder_is_said`.

## A refusal says nothing

- **Rule:** whatever is refused is the same answer: 404, an empty body, the same headers. The reason is neither told
  nor logged. Refused before the engine is asked: another scheme or host, a port, a user, any method but `GET`, a
  query. A panic is answered the same way. Only a request there is no place for is a 503, which tells of no file.
- **Why:** a reason would tell a page which files there are.
- **Enforced by:** `asked_path` and `answer` (`app/tauri/src/view_channel.rs`); the tests
  `every_refusal_is_the_same_answer`, `another_scheme_is_refused`, `another_host_a_port_or_a_user_is_refused`,
  `every_method_but_get_is_refused`, `a_query_is_refused_an_empty_one_too`, `a_panic_is_answered_as_not_found`,
  `before_the_engine_everything_is_refused`, `after_the_engines_end_everything_is_refused`.

## Every answer has a policy

- **Rule:** every answer, a refusal too, has `X-Content-Type-Options: nosniff`, `Cache-Control: no-store`,
  `Referrer-Policy: no-referrer` and a `Content-Security-Policy` with `sandbox` and `default-src 'none'`. No answer has
  `Access-Control-Allow-Origin`. The app's own policy lets pictures and frames, and nothing else, come from `view:`.
- **Why:** content the web view took for a page must run nothing, load nothing from the network and be read by no
  script.
- **Enforced by:** `answer`; the tests `the_policy_of_a_page_is_byte_for_byte`,
  `the_policy_of_anything_else_is_byte_for_byte`, `every_answer_has_the_four_headers_and_no_other`; for the app's
  policy `both_policies_are_pinned` (`app/tauri/tests/config.rs`).

## No frame leaves the app

- **Rule:** a frame of the window goes nowhere but to an address of the channel, and the window's own page nowhere at
  all: the UI never navigates it, least of all to an address of a file.
- **Why:** a page of the network in the window would stand in the app's place, and its address would tell the network
  what is shown.
- **Enforced by**, for a frame, in this order: `frame-src view:` of the app's policy, which the web view looks at
  before it asks anybody (`both_policies_are_pinned`), and the frame's `sandbox`, which keeps it from the window's page
  and from a new window (07/02); then the navigation hook, `may_open` and, for the very page shown,
  `Engine::page_navigates` (`app/tauri/src/links.rs`; the tests
  `no_frame_leaves_the_app`, `every_other_address_is_refused_and_handed_over`,
  `the_development_server_never_opens_in_a_release`, `the_plugin_asks_the_table`,
  `the_app_has_the_view_scheme_and_the_navigation_hook`). `frame-src` is never widened on the word of the hook.
- **Enforced by**, for the window's own page: the hook, and before it the lint rules that refuse `location`,
  `window.open` and an element with an address in the UI (`eslint.config.ts`, "navigation"; its tests in
  `scripts/eslint-boundaries.test.ts`).
- **Not held by the hook:** Tauri's library asks it only about an address its `Url` can parse and lets any other
  through, and a file can write one that the web view takes: `https://xn--a.<domain>/`. No policy holds the window's
  own page either, so there the lint rules stand alone.

## The channel is not a way into the app

- **Rule:** nothing of the channel calls a command. No capability names the scheme, and the key of the IPC is never
  handed to a frame.
- **Why:** Tauri takes a registered scheme for a local origin, so a script of a `view:` page would be trusted by its
  origin. The key, which Tauri gives to the main frame alone, is what stops it: without it there is no answer and the
  command does not run.
- **Enforced by:** `no_capability_names_the_view_scheme` (`app/tauri/tests/config.rs`);
  `a_request_from_the_view_origin_without_the_key_runs_nothing` and its control `the_key_alone_stands_there`; review
  for the key.

## A file that does not answer stops nothing else

- **Rule:** a request is read off the main thread, 4 of one token at a time and 16 in all; 4 096 wait, 2 048 of one
  token. Every request is answered once, and what waits for a token that ended at once. The quit waits for none. Four
  tokens whose reads hang hold all 16 (a `Reload` gives a new token): another viewer may open, as the engine does not
  count the channel's reads among the viewers that hang, and its requests wait for a read to come back.
- **Why:** a disk that hangs must stop neither the window nor another file, and a request without an answer would hang
  in the web view. The 16 bound the threads that hung reads can hold.
- **Enforced by:** `ViewChannel` (`app/tauri/src/view_channel.rs`); the tests
  `a_group_that_hangs_does_not_stop_another`, `a_fifth_request_of_a_group_waits`,
  `a_seventeenth_read_waits_whatever_its_group`, `the_2049th_waiting_request_of_a_group_is_answered_busy`,
  `the_4097th_waiting_request_is_answered_busy`, `every_request_is_answered_once`,
  `what_waits_for_a_token_that_ended_is_refused_at_once`,
  `a_waiting_request_whose_answer_panics_stops_neither_the_others_nor_the_events`,
  `a_request_is_answered_off_the_thread_that_asked`. That the quit waits for none is held by review: the threads are
  never joined.

## Every reader is bounded

- **Rule:** whatever a file holds, reading it has a limit on bytes, depth, number, pixels or time, each a constant of
  its own. What is above it is shown in a simpler mode, or cut, and a note says so. Nothing recurses by the depth of a
  file.
- **Why:** a small file can ask for any amount of memory or time.
- **Enforced by**, each limit with its test:

  | What                     | Constants                                                                      | Tests                                                                                                                                                                     |
  | ------------------------ | ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | what a file is           | `HEAD_BYTES`                                                                   | `at_most_64_kib_are_read_for_the_info`                                                                                                                                    |
  | the rows of a text       | `VIEWER_ROWS`, `WINDOW_BYTES`, `ROW_BYTES`                                     | `no_window_is_larger_than_its_limits`, `reads_at_most_two_mib_to_show_the_end`, `no_row_is_longer_than_sixteen_kib`                                                       |
  | its colours              | `WHOLE_TEXT`, 5 s and 20 000 runs an answer in the UI                          | `a_text_above_the_limit_is_not_whole_and_not_given`, `ends a worker that takes too long for the text, and starts no other`, `the rows from the one with too many runs on are not answered` |
  | a search                 | `REGEX_SIZE`, `PIECES`, `MARKS_WORK`, `WINDOW_MARKS`                           | `a_pattern_too_large_is_told_from_a_wrong_one`, `an_expression_of_too_many_pieces_is_too_large`, `rows_that_cost_too_much_to_mark_are_shown_with_the_found_one_marked`, `no_window_has_more_marks_than_the_limit` |
  | a copy                   | `COPY_LIMIT`                                                                   | `a_selection_above_the_limit_is_not_read_and_says_so`, `a_text_that_grows_above_the_limit_as_it_is_decoded_is_not_copied`                                                 |
  | a table                  | `STRUCTURED_LIMIT`, `TABLE_ROWS`, `TABLE_COLUMNS`                              | `a_file_above_50_mb_is_shown_as_text_and_none_of_it_is_read_whole`, `too_many_rows_name_the_limit`, `too_many_columns_name_the_limit`                                     |
  | a tree                   | `STRUCTURED_LIMIT`, `TREE_NODES`, `TREE_DEPTH`                                 | `too_deep_and_too_many_say_which`                                                                                                                                         |
  | a document               | `MARKDOWN_LIMIT`, `MARKDOWN_BLOCKS`, `MARKDOWN_INLINES`, `MARKDOWN_DEPTH`, `MARKDOWN_NESTING` | `a_file_above_8_mib_is_shown_as_text_and_says_so`, `block_20001_cuts_the_document`, `a_table_of_empty_cells_cuts_at_the_inlines`, `ten_thousand_nested_quotes_are_32_deep`, `lines_under_too_many_open_lists_cut_before_them` |
  | a page                   | `PAGE_LIMIT`, `PAGE_DEPTH`, `PAGE_ATTRIBUTES`, `PAGE_COPIES`, `PAGE_LINKS`, `STYLE_LIMIT` | `a_file_above_16_mib_is_shown_as_text`, `element_513_is_too_deep`, `attribute_1025_is_too_deep`, `a_drawing_that_copies_itself_too_often_is_too_deep`, `link_10001_loses_its_href`, `a_style_above_4_mib_is_not_served` |
  | a picture                | `PICTURE_LIMIT`, `PICTURE_PIXELS`, `DECODE_PIXELS`, `PICTURE_SIDE`, `DECODES`  | `a_picture_above_the_limit_is_refused`, `a_png_of_too_many_pixels_goes_through_the_decoder`, `a_header_of_100_001_by_100_001_pixels_is_too_large_undecoded`, `a_large_picture_is_no_larger_than_the_side`, `never_more_than_two_pictures_are_decoded_at_once` |
  | the system's thumbnail   | `PREVIEW_WAIT`                                                                 | `a_thumbnail_that_does_not_come_in_time_is_silent_and_cancelled_and_its_late_answer_is_dropped`                                                                           |
  | a phone's file           | `PHONE_LIMIT`, `QUICK_PHONE_LIMIT`                                             | `a_phones_file_above_the_limit_is_not_read_and_says_so`, `a_large_file_of_a_phone_is_not_read`                                                                            |
  | an address               | `ADDRESS_LENGTH`                                                               | `an_address_that_is_too_long_is_refused`                                                                                                                                  |

## A drawing is counted before a browser draws it

- **Rule:** an SVG is drawn only when what a browser makes of it is known and not too much. One function, `check_svg`
  (`crates/html/src/svg.rs`), is asked at the look at a file and again on the very bytes that are served, beside a
  document and a page too. It refuses:
  - more than `PAGE_COPIES` (100 000) copied by `use`, copies in a circle, and more than `PAGE_DEPTH` elements in each
    other;
  - an entity that may bring elements along, and one that may be a part of an address or of a `style`;
  - an address `data:` that is anything but a raster picture or a font (`image/…`, `font/…`, `application/…font…`,
    `application/octet-stream`), so no other SVG and no style sheet lies inside;
  - with two markers or more, one in another, however it is set: by an attribute, a `style`, a class of the sheet,
    inheritance or a `use`. A sheet that sets a marker by plain `.class` rules is read, so an ordinary diagram is drawn;
    any other sheet that sets one is refused;
  - any file where a name that matters is not sure (a default of the document type, an entity, an animation, a control
    character or a broken escape in the address of a `use`): for the copies when it has a `use`, for the markers when it
    has two or more;
  - what is not well-formed, or in an encoding we do not read.
- **What becomes of a refused one:** a file opens as its text with a note. Beside a document or a page it is not found.
  In a page an address that holds a refused SVG is dropped, and a `style` that holds one is left out; in a `<style>` or
  a `.css` one such SVG, in a comment too, takes the whole sheet with it. What the SVGs inside one page copy is counted
  together, and that of each `.css` by itself. Raster pictures and fonts in `data:` stay.
- **In a page** a `marker` holds no other: inside one the marker attributes, a `style` that sets one and the `href` of a
  `use` go. So the lines of such a marker stay and their ends go, as `make_safe` writes while it reads.
- **Why:** a kilobyte of nested copies stops the window for as long as the browser draws it.
- **Enforced by:** `check_svg`, `check_style` and `make_safe` (`crates/html`); the tests of
  `crates/html/src/svg/tests.rs`, among them `six_levels_of_ten_copies_are_too_much_however_a_use_is_written`,
  `an_address_of_any_type_but_a_picture_or_a_font_is_too_much`, `markers_in_markers_are_too_much_however_they_are_set`,
  `a_name_that_the_tag_does_not_say_is_too_much_where_something_is_copied` and, for what must stay drawn,
  `a_diagram_whose_classes_set_its_markers_is_drawn` and
  `the_address_of_a_picture_or_a_link_does_not_matter_beside_a_copy`;
  `a_picture_that_is_a_dear_drawing_loses_its_address`, `a_style_that_holds_a_dear_drawing_is_left_out`,
  `a_marker_in_a_page_holds_no_other` (`crates/html/src/tests.rs`);
  `a_drawing_of_which_a_browser_would_make_too_much_opens_as_its_text` and
  `a_drawing_that_became_too_much_is_not_given_any_more` (`crates/engine/tests/it/viewer_beside.rs`).
- **Not bounded:** what drawing costs by itself, such as a marker on a line of many points, filters and long selectors
  ([`../known-issues/ui-dear-drawing-stops-the-window.md`](../known-issues/ui-dear-drawing-stops-the-window.md)).

## Content stays in the window

- **Rule:** no word of a shown file is in what an agent reads, in the debug journal, a log, an error or a `Debug` text.
- **Why** and **Enforced by:** [`privacy.md`](./privacy.md), "A file's content and an agent".

## What is not held

- **A fault in a decoder of macOS** works in our own process: a crafted picture that breaks `ImageIO` ends the app. The
  idea [`decode-in-a-helper.md`](../ideas/decode-in-a-helper.md) would hold it.
- **The Quick Look panel and the system's thumbnail** follow macOS's rules, not these. The panel opens by the user's own
  press alone; no thumbnail is asked for a file whose name is of a page, a document or another kind the viewer draws.
- **The keyboard in a page**: Tab goes into a page, and there the keys are the page's. `Escape` closes nothing until Tab
  has left it. No script runs there, so nothing can hold the focus.
