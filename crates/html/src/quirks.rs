//! Which document types ask for the layout of today.

use html5ever::tokenizer::Doctype;

/// How the public names of the standards after HTML 4.0 start, in lower case.
const PUBLIC: [&str; 3] = ["-//w3c//dtd html 4.01//", "-//w3c//dtd xhtml 1.0 ", "-//w3c//dtd xhtml 1.1//"];

/// Those that ask for it only with an address.
const PUBLIC_WITH_AN_ADDRESS: [&str; 2] = ["-//w3c//dtd html 4.01 frameset//", "-//w3c//dtd html 4.01 transitional//"];

/// What a program writes that cannot write `<!DOCTYPE html>`.
const ADDRESS: &str = "about:legacy-compat";

/// Whether a page with `doctype` is laid out as today. Any other is laid out in the way of old browsers, as a page without
/// a document type is; so is one that browsers of today know and this list does not.
pub(crate) fn is_of_today(doctype: &Doctype) -> bool {
    if doctype.force_quirks || doctype.name.as_deref() != Some("html") {
        return false;
    }
    let address = doctype.system_id.as_deref();
    let Some(public) = doctype.public_id.as_deref().map(str::to_ascii_lowercase) else {
        return address.is_none_or(|address| address == ADDRESS);
    };
    let starts = |names: &[&str]| names.iter().any(|name| public.starts_with(name));
    starts(&PUBLIC) || (address.is_some() && starts(&PUBLIC_WITH_AN_ADDRESS))
}
