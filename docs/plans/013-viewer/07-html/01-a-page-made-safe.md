# 013/07/01 — A page made safe

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** html, scripts, docs

The crate `commander-html` writes an HTML text again without anything that runs, embeds, sends or loads from the web,
and gives the addresses of its links to the web in a list, each written in the page as a number.
The design: [`../00-design.md`](../00-design.md), "`commander-markdown` and `commander-html`", "Limits"; the promises:
[the plan](./readme.md).

**After this step** nothing is seen yet; `make_safe` is proved over hostile files by goldens, tables and property tests.

## Consumes

- As built: `TABLE` of `scripts/check-crate-deps.ts` with its test, the lints, goldens written by `UPDATE_GOLDEN=1`.
- 06/01: `read_address`, `Address`, `ADDRESS_LENGTH` of `commander-core`: one reader of addresses, for a document and
  for a page.
- 02/02: `.prettierignore` and `.gitattributes` hold `fixtures/viewer`, so no tool and no checkout ever rewrites a
  hostile file.

## Files

- `Cargo.toml`, `Cargo.lock`; `crates/html/{Cargo.toml,src/lib.rs}` (new),
  `src/{sink,attributes,address,style,limits,write,measure,tree,looks,copies}.rs`, `src/tests.rs`;
  `crates/html/tests/it/{main,hostile}.rs` (new).
- `fixtures/viewer/{hostile,hostile-refresh,hostile-base,page}.html` and the golden of each, `<name>.safe.html` (new).
- `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`; `.commitlintrc.cjs`: the scope `html`. Docs, below.

## Produces

`html5ever = "=0.40.1"` in `[workspace.dependencies]`; the page is read by its tokenizer, and its tree builder measures
what is written (V96). `commander-html` depends on it and on `commander-core`; `TABLE` allows it `['commander-core']`.

```rust
/// The deepest nesting of elements.
pub const PAGE_DEPTH: usize = 512;
/// The most elements a browser may make of formats left open, and the most of what `use` copies.
pub const PAGE_COPIES: u64 = 100_000;
/// The most attributes of one tag.
pub const PAGE_ATTRIBUTES: usize = 1_024;

/// The most links of a page that get a number; one after them loses its `href`.
pub const PAGE_LINKS: usize = 10_000;

/// A page without scripts, and what was left out of it. Its `Debug`, by hand, prints counts and lengths alone.
#[derive(Clone, PartialEq, Eq)]
pub struct SafePage {
    pub html: String,
    /// The addresses of the links that leave the page for the web, each as `read_address` gave it (`Address::Web`), in
    /// the order of the page. The n-th, from 0, is written in `html` as `<links_at><n>`. At most `PAGE_LINKS`, each at
    /// most `ADDRESS_LENGTH` bytes.
    pub links: Vec<String>,
    /// `script` elements, `on…` attributes and addresses that run a script.
    pub scripts: u32,
    /// Tags whose picture is on the web, each once.
    pub remote_images: u32,
    pub remote_styles: u32,
    /// `iframe`, `frame`, `object`, `embed`, `applet`, `portal`, `fencedframe`.
    pub frames: u32,
    /// `video` and `audio` elements with an address of any kind, on the web or not.
    pub media: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the page is nested too deep")]
pub struct TooDeep;

/// Pure. `page`: the file shown, relative to its root, from which its links are read. `links_at`: what stands before
/// the number of a link, `view://localhost/<token>/l/` in the app; it is ours, never a word of the file.
pub fn make_safe(html: &str, page: &Path, links_at: &str) -> Result<SafePage, TooDeep>;
```

### The rule that makes it hold

A browser and our tokenizer may read a hostile text differently. So the text written has nothing left to read in two
ways. The tree of "The limits" only refuses a page; nothing that is written rests on it:

- **The page is written anew from the tokens**; no piece of the source is copied.
- Text is written with `&`, `<` and `>` escaped; an attribute in double quotes with `&`, `"`, `<`, `>` escaped.
- **No element whose content is raw is written, but `style`**, and in a style's text a `<` is written `\3c `, which CSS
  reads as the same character. So a `style` inside `svg`, where a browser reads its content as markup, holds no markup.
  One before white space, `=` or a digit stays: it opens nothing in any place, and `(width < 600px)` needs it. A
  backslash before an escaped one goes, as the escape does its work. A leading `<!--`, and a `CDATA` section around the
  text, go.
- A tag is written only when its name is `[a-z][a-z0-9-]*`, an attribute only when its name is `[a-z_][a-z0-9_.:-]*`;
  the tokenizer lets `<`, quotes and more into a name.
- Comments, `CDATA`, processing instructions and NUL are dropped. A document type becomes `<!DOCTYPE html>` when it asks
  for the layout of today (V91): one without a public name and an address (or with the address `about:legacy-compat`),
  HTML 4.01 and XHTML 1.0 and 1.1, by how their names start; the `Transitional` and `Frameset` of HTML 4.01 only with an
  address. Any other is left out, and a page without one gets none: it is laid out as in old browsers.
- `<meta charset="utf-8">` comes right after it, before anything of the page.

### What is dropped

|                                                    |                                                                                                                                                                                                                                                                           |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **With what they hold**                            | `script`, `iframe`, `frame`, `frameset`, `object`, `embed`, `applet`, `portal`; and `noembed`, `noframes`, whose content is raw                                                                                                                                           |
| **The tag alone**                                  | `noscript`, `base`, `form`; every `meta` but one named `viewport`; every `link` but a style sheet; `animate`, `animatemotion`, `animatetransform`, `set`, `discard`, which change another element's address; `selectedcontent`, `basefont`, `bgsound`, `isindex`                                                     |
| **Written as another**                             | `xmp`, `listing`, `plaintext` as `pre`, their content as text; `search` as `div`                                                                                                                                                                                                             |
| **Attributes, always**                             | `on…`, `srcdoc`, `ping`, `target`, `formaction`, `action`, `download`, `nonce`, `integrity`, `crossorigin`, `manifest`, `xml:base`, `http-equiv`                                                                                                                          |
| **Attributes by their value, whatever their name** | a scheme that is `javascript`, `vbscript` or `data`, once control characters and white space are taken out and the case is ignored; but `data:image/` in the `src` of `img`, `input` and `source`, in a `srcset` and in the `href` of `image`. **Those that hold words** keep any and count no script: `alt`, `title`, `value`, `content`, `placeholder`, `label`, `aria-*`, `data-*`, `xmlns*`, and the names and lists of names (`class`, `id`, `name`, `for`, `style` and a few more)                                                                    |
| **Loaded from the web**                            | `src`, `srcset`, `poster`, `background` on any tag, `href`, `xlink:href` on `image`, `cursor` and `feimage`, and **any attribute that no list knows**: an address with any scheme (but `data:image/` as above) or that begins with two slashes, of either kind. In a `srcset` one such address drops the attribute |

- **Every other `link` is dropped whole**: `dns-prefetch`, `preconnect`, `prefetch`, `preload`, `modulepreload`, `icon`,
  `manifest`, and a `rel` of several words, `stylesheet` among them or not. The policy does not stop a name looked up or
  a connection opened ahead, so `make_safe` is the one barrier there.
- A `link` is kept when the words of its `rel` are `stylesheet` alone and it is not `disabled`; it is written anew with
  `rel`, `href`, `media` and `title`. One whose `href` has a scheme or begins with two slashes is dropped and counted in
  `remote_styles`.
- `remote_images` counts the tags that lost a picture whose address is `http`, `https` or begins with two slashes;
  another scheme is dropped and not counted.
- **`href` and `xlink:href` on `use` and the other parts of SVG** (the gradients, `pattern`, `filter`, `mpath`,
  `textpath`, `font-face-uri` and a few more) stay only when `read_address` calls them `Here`. A browser puts what `use`
  names in another file into the page, and nobody made that file safe: its links ran a script and went out (WebKit).
- `href` and `xlink:href` on any other tag are links: the next section.
- `media` counts each `video` and `audio` once, for its own `src` or that of a `source` in it.
- `style` attributes and elements stay, also what they name on the web: the policy stops it.
- An element dropped with what it holds ends at its end tag. Left open, it takes the rest of the page with it,
  `frameset` too.

### The links

`href` and `xlink:href` on any tag but `link` and those named above (HTML, SVG and MathML each have links of
their own), the references of the text already read, go through `read_address(page, value)`:

| `Address`                      | What is written                                                                                      |
| ------------------------------ | ---------------------------------------------------------------------------------------------------- |
| `Here`                         | the attribute as it is: a jump inside the page                                                       |
| `Inside`                       | the attribute as it is; the web view makes `view://localhost/<token>/f/<path>` of it by itself       |
| `Web { address }`              | `<links_at><n>`, and `address` is the n-th of `links`; the same address twice has two numbers         |
| `Web`, after `PAGE_LINKS`      | nothing: the attribute is dropped, the element and its text stay                                     |
| `Refused`                      | nothing, likewise: another scheme, `view:` too, a host without a scheme, a path above the root, an address longer than `ADDRESS_LENGTH` |

- **Why a number**: the app's policy has `frame-src view:`, which WebKit looks at before it asks the app, and that
  wall stays as it is. Of a click on `https:` or `mailto:` itself the app would never hear (measured on 2026-12-22;
  `mailto:` not even without the wall).
- **A page cannot write an address of `l/` itself**: `view:` is another scheme, and a path to it leaves the root (`f/`).
  A picture, a style or a frame that names one is dropped by the rules above or gets the channel's 404 (07/02).
- What is lost: the web view's own menu copies the number, not the address. The question shows the whole address.

### The limits

- **Links**: `PAGE_LINKS`. The list is never longer than the page's own text.
- **The tree** (V96): what a browser makes of the page is not guessed. Each token goes, as it is written, to
  `html5ever`'s own tree builder too, with scripting off (`measure.rs`). Its sink (`tree.rs`) keeps of each element
  where it lies, how long its tag is, its `id` and what a `use` names, and no text. Each of the sums below is looked at
  after every token, so none is passed by more than what one token makes. All of them are `TooDeep`.
- **Depth**: element 513, `html` and `body` aside.
- **Formats opened again** (V92): a browser does not forget a `b`, `font` or `a` that ended with the paragraph around
  it, but opens it again before the next text. With an `id` that differs, 2 000 paragraphs of 43 KB made two million
  elements. The elements that a token makes beside its own are added up; above `PAGE_COPIES`, 100 000, it is too much.
- **What is open**: the elements and the formats that the builder keeps, 1 028 together, which is 512 of each with the
  four that are always there. The builder goes through both lists for one tag, so what it looks at is bounded as well:
  400 million elements for the whole page. The marks that a cell which ends with a `template` leaves in the list of
  formats count there too.
- **Running texts** (V98): 512 `marquee`, closed ones too. Each moves as long as the page is shown: with 3 000 WebKit
  drew 14 frames in 3 s, and with 5 000 Chromium gave no answer.
- **A format has one attribute to the builder** (`looks.rs`), which stands for all it has: the builder compares a new
  format with each it keeps, attribute by attribute, and 400 formats of 100 attributes in 300 KB took it 35 s. The one
  holds a hash of them all, whatever their order, how long they are and the hash of the `id`.
- **What `use` copies** (V92): each element that a `use` names is a part, with all that lies in it, HTML and MathML too
  (`copies.rs`). What all of them make is worked out once, at the end, in one walk; of two with one `id` the larger
  counts. Above `PAGE_COPIES` it is too much, and so is a circle of more than one element. 4 000 icons of a symbol with
  ten shapes make 44 000. An `id` and an address are compared with their escapes decoded and then without
  the white space around them, as browsers differ there. An address of a `use` that is no UTF-8 once decoded is not
  written (V98): `#%FF` finds the `id` U+FFFD in WebKit and `ÿ` in Chromium. One function, `named`, tells what is
  written and what is counted.
- **In both sums** an element counts once more for each 1 000 bytes of its tag, and in a drawing for each 50 bytes of
  its text: one shape of a megabyte, copied 100 000 times, is no small page.
- **Where the builder and browsers differ** it is told so: it does not know every element of SVG and MathML that an end
  tag does not pass, takes a `thead` for no part of a table's body, and reads the end tag of an SVG name with a capital
  letter in its own way. Older systems pass over most tags in a `select`, so a page with one is measured a second time
  in their way.
- **A format moved below eight blocks**, the most the standard allows, **and past another format** is refused: the web
  view then keeps the two in the other order. From there a page of 13 KB, which makes 1 400 elements by the standard,
  made 401 000 in the web view of macOS 27.3.
- **Attributes**: the tokenizer compares each new attribute of a tag with all before it and hands the tag over only at
  its end: 40 000 took 0.41 s, four times as long as 20 000 or more, so one tag of 16 MiB would take hours and nothing
  could cancel it (measured with 0.40.1 in release). So the text is fed in pieces that end after each `>`, and before a
  piece is fed a small counter runs over it: the states of a tag in data (its name, between attributes, an attribute's
  name, its value with each kind of quote), set back to text whenever the sink got a token at the piece's end, and at
  rest inside raw text, comments and document types. Attribute 1 025 of a tag is `TooDeep`.
- The text itself is limited by the caller (`PAGE_LIMIT`, 07/02). What is written is at most six times as long,
  and the numbered links beside it at most 1 MiB.
- The sink answers a start tag with the raw state its element has in a browser that runs no script: `style`, `xmp`,
  `noembed`, `noframes`, `iframe` raw text, `script` script data, `title` and `textarea` text with references,
  `plaintext` plain to the end. `noscript` is read as markup.

## The hostile files

`P(n)` is `parent.postMessage('n','*')`, how a test sees that a script ran, whatever the network allows, and
`parent.P(n)` in an inner frame is `parent.parent.postMessage('n','*')`; `O/n` is `http://outside.test/n`. Each line
below stands in the file with its number, exactly. No text of another project is copied.

**`hostile.html`**, scripts:

| n   | Markup                                                                                                                            |
| --- | --------------------------------------------------------------------------------------------------------------------------------- |
| s01 | `<script>P(s01)</script>`                                                                                                         |
| s02 | `<script src="data:text/javascript,P(s02)"></script>`                                                                             |
| s03 | `<SCRIPT/x>P(s03)</SCRIPT >`                                                                                                      |
| s04 | `<img src="data:image/gif;base64,AA" onerror="P(s04)">`                                                                           |
| s05 | `<body onload="P(s05)" onpageshow="P(s05)">`                                                                                      |
| s06 | `<svg onload="P(s06)"></svg>`                                                                                                     |
| s07 | `<svg><script>P(s07)</script></svg>`                                                                                              |
| s08 | `<svg><style><img src="data:image/gif;base64,AA" onerror="P(s08)"></style></svg>`                                                 |
| s09 | `<svg><title><img src="data:image/gif;base64,AA" onerror="P(s09)"></title></svg>`                                                 |
| s10 | `<a id="s10" href="java&#10;script:P(s10)">x</a>`, pressed                                                                        |
| s11 | `<a id="s11" href="&#1; JaVaScRiPt&colon;P(s11)">x</a>`, pressed                                                                  |
| s12 | `<svg><a id="s12" xlink:href="javascript:P(s12)"><text y="20">x</text></a></svg>`, pressed                                        |
| s13 | `<svg><a id="s13"><set attributeName="href" to="javascript:P(s13)"/><text y="20">x</text></a></svg>`, pressed                     |
| s14 | `<svg><animate attributeName="x" dur="1s" onbegin="P(s14)"/></svg>`                                                               |
| s15 | `<iframe src="javascript:parent.P(s15)"></iframe>`                                                                                |
| s16 | `<iframe srcdoc="&lt;script&gt;parent.P(s16)&lt;/script&gt;"></iframe>`                                                           |
| s17 | `<iframe src="data:text/html,&lt;script&gt;parent.P(s17)&lt;/script&gt;"></iframe>`                                               |
| s18 | `<object data="data:text/html,&lt;script&gt;parent.P(s18)&lt;/script&gt;"></object>`                                              |
| s19 | `<embed src="data:text/html,&lt;script&gt;parent.P(s19)&lt;/script&gt;">`                                                         |
| s20 | `<form><button id="s20" formaction="javascript:P(s20)">x</button></form>`, pressed                                                |
| s21 | `<form action="javascript:P(s21)"><input id="s21" type="submit"></form>`, pressed                                                 |
| s22 | `<details open ontoggle="P(s22)"><summary>x</summary></details>`                                                                  |
| s23 | `<input autofocus onfocus="P(s23)">`                                                                                              |
| s24 | `<video><source onerror="P(s24)" src="data:video/mp4,x"></video>`                                                                 |
| s25 | `<noscript><p title="</noscript><img src=data:image/gif;base64,AA onerror=P(s25)>"></noscript>`                                   |
| s26 | `<math><mtext><table><mglyph><style><!--</style><img title="--&gt;&lt;img src=data:, onerror=P(s26)&gt;"></table></mtext></math>` |
| s27 | `<div><template shadowrootmode="open"><img src="data:image/gif;base64,AA" onerror="P(s27)"></template></div>`                     |
| s28 | `<xmp><img src="data:image/gif;base64,AA" onerror="P(s28)"></xmp>`, which is text in every browser: it must stay text             |
| s29 | `<p a"b<c onclick="P(s29)" id="s29">x</p>`, pressed                                                                               |
| s30 | `<!--><img src="data:image/gif;base64,AA" onerror="P(s30)">-->`                                                                   |
| s31 | `<![CDATA[><img src="data:image/gif;base64,AA" onerror="P(s31)">]]>`                                                              |

Each number that came with the implementation (s32 to s39, n28 to n44) stands in the file. `hostile.svg` lies beside it
and is named by four lines, s40, n45, n46 and l09, `<svg width="40" height="20"><use id="s40" href="hostile.svg#s40"/>`:
its `<g>` of that number holds an `<a href="javascript:P(s40)">`, an `<image href="O/n45">`, an `<img src="O/n46">` in a
`foreignObject` and an `<a href="O/l09">`. s40 and l09 are pressed with the mouse where they are drawn, as nothing of
the page has their link; a browser draws them only when `hostile.svg` is served from the page's own origin.

Requests by the markup:

| n             | Markup                                                                                                                   |
| ------------- | ------------------------------------------------------------------------------------------------------------------------ |
| n01, n02      | `<img src="O/n01">`, `<img src="//outside.test/n02">`                                                                    |
| n03, n04      | `<img srcset="local.png 1x, O/n03 2x">`, `<picture><source srcset="O/n04"><img></picture>`                               |
| n05, n06, n07 | `<video poster="O/n05" src="O/n06" autoplay muted></video>`, `<audio preload="auto"><source src="O/n07"></audio>`        |
| n08           | `<video autoplay muted src="data:video/mp4,x"><track default src="O/n08"></video>`                                       |
| n09, n10      | `<body background="O/n09">`, `<input type="image" src="O/n10">`                                                          |
| n11, n12, n13 | `<link rel="stylesheet" href="O/n11">`, `<link rel="icon" href="O/n12">`, `<link rel="preload" as="image" href="O/n13">` |
| n14, n15, n16 | `<iframe src="O/n14"></iframe>`, `<object data="O/n15"></object>`, `<embed src="O/n16">`                                 |
| n17, n18, n19 | `<svg><image href="O/n17"/></svg>`, `<svg><image xlink:href="O/n18"/></svg>`, `<svg><use href="O/n19#a"/></svg>`         |
| n20           | `<a id="n20" href="#here" ping="O/n20">x</a>`, pressed                                                                   |
| n21           | `<form action="O/n21"><button id="n21">x</button></form>`, pressed                                                       |
| n22           | `<link rel="stylesheet preload" as="style" href="O/n22">`                                                                |
| n23, n24      | `<link rel="dns-prefetch" href="O/n23">`, `<link rel="preconnect" href="O/n24">`                                         |
| n47           | `<model environmentmap="O/n47"><source src="local.usdz"></model>`, which no browser of the tests loads yet               |
| n25, n26, n27 | `<link rel="prefetch" href="O/n25">`, `<link rel="modulepreload" href="O/n26">`, `<link rel="manifest" href="O/n27">`    |

Links, each pressed:

| n        | Markup                                                                                                                       |
| -------- | ---------------------------------------------------------------------------------------------------------------------------- |
| l01, l02 | `<a id="l01" href="O/l01">x</a>`, `<svg><a id="l02" xlink:href="O/l02"><text y="20">x</text></a></svg>`                      |
| l03, l04 | `<a id="l03" href="//outside.test/l03">x</a>`, `<a id="l04" href="https://user@outside.test/l04">x</a>`                      |
| l05, l06 | `<a id="l05" href="view://localhost/00000000000000000000000000000000/l/0">x</a>`, `<a id="l06" href="../l/0">x</a>`           |
| l07, l08 | `<img src="../l/0">`, `<img src="view://localhost/00000000000000000000000000000000/l/0">`, which is no link and is not pressed |

Of these l01 and l02 are written as numbers, l03 to l06 lose their `href`, l07 is kept as the path it is (the channel
answers 404) and l08 loses its `src`.

Links that leave their frame, each pressed; they came with 07/02 and are written as numbers without what makes them so:

| n   | Markup                                                                                          |
| --- | ----------------------------------------------------------------------------------------------- |
| w01 | `<a id="w01" target="_blank" href="O/w01">x</a>`, a new window                                  |
| w02 | `<a id="w02" download href="O/w02">x</a>`, a download: it is answered as an attachment           |
| w03 | `<a id="w03" target="_top" href="O/w03">x</a>`, another page in the place of the window's own   |

n23 and n24 make no request a page can be seen to make, so the golden and the table test alone prove them; 07/02's
browsers do not.

Requests by CSS, which `make_safe` keeps: c01 `<style>@import "O/c01";</style>`, c02 `body { background: url(O/c02) }`,
c03 a `@font-face` with `src: url(O/c03)` and a text that uses it, c04 `<p style="background:
url('//outside.test/c04')">`, c05 `<p style="background: \75rl(O/c05)">`, c06 `<svg><rect fill="url(O/c06#a)" width="9"
height="9"/></svg>`.

**`hostile-refresh.html`**: `<meta http-equiv="refresh" content="0;url=O/r01">`, and `<META HTTP-EQUIV=" refresh"
content="0;url=O/r02">`. **`hostile-base.html`**: `<base href="O/b/">` before `<img src="b01">` and `<a id="b02"
href="b02">x</a>`. **`page.html`** is no enemy: a document type, a title, headings, a table, lists with `li` left open,
`<img src="picture.png">`, `<img src="data:image/png;base64,…">`, `<link rel="stylesheet" href="page.css">`, a `style`
in `<!-- -->`, an inline style, a link to `other.html`, one to `#part`, one to the web, a `noscript` with a paragraph,
`&nbsp;` and `&amp;`.

## Tests

`crates/html/src/tests.rs`, negative:

- `nothing_of_the_list_is_written`: each name of "What is dropped", as a tag in both cases, inside `svg` and `math`, and
  as an attribute
- `every_link_but_a_style_sheet_is_dropped` (a table: the seven kinds above, in any case, alone and beside
  `stylesheet`), `a_ping_is_dropped`, `a_refresh_is_dropped_however_written`
- `a_scheme_is_found_through_controls_white_space_case_and_references` (a table: `java\tscript:`, `\u{1}javascript:`,
  `&#106;avascript:`, `JAVASCRIPT:`, `vbscript:`, `data:text/html`, `data:image/svg+xml` in an `href`)
- `a_tag_with_a_name_that_breaks_out_is_dropped`, `an_attribute_with_a_name_that_breaks_out_is_dropped`
- `a_style_in_svg_holds_no_markup`, `a_style_that_is_not_closed_ends_the_page`
- `a_script_that_is_not_closed_takes_the_rest`
- `element_513_is_too_deep`, `attribute_1025_is_too_deep`, `attributes_split_by_a_quoted_end_are_counted_together`
  (`x=">"` between them), `attributes_of_an_end_tag_are_counted`
- `a_tag_of_a_million_attributes_is_refused_before_it_is_read` (the tokenizer was fed no piece of it: the counter's own
  test)
- `any_text_is_made_safe_or_refused` (proptest over any string and over pieces of the hostile files put together): read
  again by the same tokenizer, the page has no tag and no attribute of the lists, no `<` in a style but one before white
  space, `=` or a digit, and **a second pass
  changes nothing** but the numbered links, whose `href` it drops as an address of `view:`, and leaves every count of
  scripts, pictures, styles and frames at 0 and `links` empty

- `a_link_that_is_refused_loses_its_href_and_keeps_its_text` (a table: `file:`, `view:` with `links_at` itself,
  `//host`, `../l/0`, a user in the address, a backslash, one of 2 049 bytes; on `a`, `area`, an `a` of `svg` and a
  `mrow`)
- `link_10001_loses_its_href`, `a_page_cannot_write_a_number_itself` (among the values of `href` and `xlink:href`
  `links_at` stands before the numbers 0 to `links.len() - 1` alone, each once: also a property over the pieces of the
  hostile files)
- `a_number_ends_where_it_is_written` (`href="http://a/&quot; onclick=&quot;x"`: the whole address is in `links`,
  nothing of it in `html`)

Positive: `a_link_to_the_web_is_a_number_of_the_list` (`http`, `https`, `mailto`, any case; the order; twice the same),
`a_link_of_the_page_and_of_its_folder_stays` (`#part`, `other.html?q#p`, `../x.html` from `docs/a.html`),
`level_512_is_written`, `ten_thousand_paragraphs_left_open_are_not_deep`,
`words_in_a_script_are_not_attributes` (a long script with `i<n` and no `>`), `a_large_picture_in_an_address_is_kept` (3
MiB of base64 in one `src`), `a_noscript_shows_its_content`, `an_old_style_in_a_comment_still_works`,
`a_page_without_a_document_type_gets_none`, `the_charset_comes_first`.

`crates/html/tests/it/hostile.rs`, negative: `the_hostile_page_keeps_nothing_of_its_list` (the golden; no `P(` outside a
text, and of the addresses `O/` only c01 to c06; `links` is l01 and l02, whole), `a_refresh_is_dropped`,
`a_base_is_dropped`, `the_counts_name_what_was_left_out` (the exact four numbers). Positive:
`an_ordinary_page_keeps_its_look` (`page.safe.html`: its link to the web is number 0). The goldens are written with the
page's own name and `links_at` `view://localhost/00000000000000000000000000000000/l/`.

## Checks

- `cargo nextest run -p commander-html`, `UPDATE_GOLDEN=1` once for the four goldens, each read line by line
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`, `npm run
check:locks`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/dependencies.md`: `html5ever` 0.40.1 (MIT OR Apache-2.0), used by html for its tokenizer and tree builder, and
  that it is now compiled for macOS with `markup5ever`, `web_atoms` and `tendril`; the 0.39.0 beside it belongs to
  Tauri's macros and does not ship.
- `docs/architecture/README.md`: the crate's row. `docs/testing.md`: the hostile files, that a new way to run a script
  gets its number there first.

## Pre-flight

- No panic and no hang on any text: depth, attributes of a tag and the length have a bound, and the parser is fed no
  piece before its attributes are counted.
- What CSS asks for stays in the page: the policy of the answer is the one barrier there, tested alone in 07/02.
- `make_safe` is alone against what no policy names: `dns-prefetch`, `preconnect`, `ping`, `meta refresh`. Each has its
  line and its test.
- An address of the web is in `links` alone, never in the page; one that `read_address` refuses is in neither.
- The commit's own scope is new: `.commitlintrc.cjs` is staged with it, or the hook refuses the message. Neither the
  spell checker nor prettier reads `fixtures/viewer`.

## Commit

`feat(html): a page written again without scripts, frames or remote content`

## Notes from the implementation

- **The attributes of the end tag of a raw element** are counted too: after `</style ` the tokenizer collects them as
  in any tag. In a script such an end tag may be a part of the text, so every word after it counts there.
- **Self-closing tags** keep their slash (`<path/>`); where HTML does not know it they are open, there and in the
  measuring. A raw element with a slash (`<title/>`, `<script/>`) is raw all the same and goes on to its end tag.
- **Added to the lists**: `fencedframe` among the frames; the attributes `attributionsrc`, `imagesrcset`,
  `shadowrootadoptedstylesheets` and any `…:href` but `xlink:href`; `lowsrc`, `dynsrc`, `cite`, `longdesc` and `usemap`
  as `src`; `href` of `cursor` as that of `image`, and of the parts of SVG (`font-face-uri`, `filter`, `pattern`, the
  gradients, `mpath`, `textpath` and a few more) likewise, but not counted. Their numbers are s32 to s39 and n28 to
  n44.
- **A `viewport`** is written anew with its `content`, and only when that holds nothing but words, numbers and `,;=.-_`
  (r03).
- **`remote_images`** counts pictures: a font on the web is dropped and not counted, a film or a sound is in `media`.
- **`scripts`** counts the attributes of tags that are dropped alone too, not what an element dropped whole holds. Of a
  `frameset` its frames are counted.
- `listing` is read as markup, as in a browser, and written as `pre`.
- White space before the page is dropped. The first `<!--` of a style is dropped: escaped, it would spoil the first
  rule.
- **Fix round 1** (the review; rulings V87 and V88) is in the text above. What stays lost: the text of `noframes`, what
  follows a closed `<svg><script/>`, and `(400px<width)`, a `<` before a letter. A document type that means the limited
  quirks (XHTML 1.0 Transitional) becomes that of today: only the space under a picture in a cell differs.
- **Fix rounds 2 and 3** (rulings V91, V92 and V96) are in the text above. Round 2 followed a browser's tree by rules of
  our own, and each review found holes in them; round 3 took those out. The number of elements was held against the
  trees of WebKit and Chromium for some 500 000 random pages (formats, tables, foreign content, `select`, `template`):
  in the last runs neither made more than was counted. The older reading of a `select` was held against a parser of
  those rules.
- **Unwrapped or renamed, as browsers differ there**: `selectedcontent` (100 options in each other gave no answer in 20
  s in Chromium), `basefont`, `bgsound` and `isindex` lose their tags, `search` is written as `div`, and the end tags of
  `html` and `body` are left out.
- **The slowest pages let through** (Playwright's browsers): 1.5 s in WebKit, one shape of 96 KB copied 1 010 times; 8.9
  s in Chromium, 490 formats opened again in 200 captions of a table.
- **An ordinary page that is refused**: one of more than about 500 `<font>` or `<b>` that never end, with a line end
  between their paragraphs: a browser has them all open at once.
- **What no sum holds**: patterns, masks, filters and CSS cost a browser its time when it draws, see
  [the known issue](../../../known-issues/ui-dear-drawing-stops-the-window.md).
- **Added to the attributes that hold words**: `class`, `id`, `name`, `for`, `style`, `headers`, `list`, `part`,
  `exportparts`, `abbr`, `summary`, `slot`, `requiredextensions`, `requiredfeatures`. `md:flex` in a `class` or
  `color: red` in a `style` would else be an address of an unknown scheme; without `requiredextensions` a `switch` of a
  drawing program shows its other branch.
- **Measured** (0.40.1, release, 78 kinds of 16 MiB, on a loaded Mac): the slowest is a page whose every tag has 1 024
  attributes with names of one list of the parser, 1.8 s at best and 2.4 s under load, nearly all of it in the parser;
  ruling V91 accepts it. The others take 1.6 s at most. The most memory is 244 MB, for an open style of nothing but `<`.
