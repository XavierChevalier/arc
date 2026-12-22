use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;

checks![
    a_page_is_saved_as_a_pdf,
    a_pdf_that_cannot_be_written_is_reported,
    a_page_is_prepared_for_the_printer,
    a_page_that_prints_itself_is_prepared_too,
    a_page_opened_to_be_printed_closes_afterwards,
    a_frame_that_prints_itself_leaves_the_rest_of_the_page_out,
    a_window_written_printed_and_closed_at_once_is_prepared,
    a_frame_of_another_site_cannot_print_unasked,
    words_are_found_and_counted,
    the_next_result_can_be_asked_for,
    a_word_typed_letter_by_letter_stays_on_its_first_result,
    words_are_found_again_after_a_search_was_closed,
    the_last_words_count_however_fast_they_were_typed,
];

fn is_pdf(path: &std::path::Path) -> Outcome {
    let start = std::fs::read(path).map_err(|error| error.to_string())?;
    ensure!(
        start.starts_with(b"%PDF-"),
        "{} is not a PDF",
        path.display()
    );
    Ok(())
}

fn saved(session: &mut Session) -> Result<(std::path::PathBuf, bool), String> {
    session.event("the end of the writing", |event| match event {
        EngineEvent::PdfSaved {
            path, succeeded, ..
        } => Some((path.clone(), *succeeded)),
        _ => None,
    })
}

fn a_page_is_saved_as_a_pdf(session: &mut Session) -> Outcome {
    let tab = session.show("/article", "<h1>An article</h1>")?;
    let path = session.directory.join("an article.pdf");
    session.request(EngineRequest::SavePdf {
        tab,
        path: path.clone(),
    });
    let outcome = saved(session)?;
    ensure!(outcome == (path.clone(), true), "saved as {outcome:?}");
    is_pdf(&path)
}

fn a_pdf_that_cannot_be_written_is_reported(session: &mut Session) -> Outcome {
    let tab = session.show("/unwritable", "<h1>An article</h1>")?;
    // A directory is in the way.
    let path = session.directory.clone();
    session.request(EngineRequest::SavePdf { tab, path });
    let (_, succeeded) = saved(session)?;
    ensure!(!succeeded, "a directory was replaced by a file");
    Ok(())
}

/// Gives the number of sheets.
fn ready_to_print(session: &mut Session, tab: TabId) -> Result<usize, String> {
    let path = session.event("a page ready to be printed", |event| match event {
        EngineEvent::PrintReady { tab: t, path } if *t == tab => Some(path.clone()),
        _ => None,
    })?;
    is_pdf(&path)?;
    let content = std::fs::read(&path).map_err(|error| error.to_string())?;
    let sheet = b"/Type /Page\n";
    let sheets = content.windows(sheet.len()).filter(|part| part == sheet);
    let count = sheets.count();
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(count)
}

fn a_page_is_prepared_for_the_printer(session: &mut Session) -> Outcome {
    let tab = session.show("/printed", "<h1>An article</h1>")?;
    session.request(EngineRequest::Print { tab });
    let sheets = ready_to_print(session, tab)?;
    ensure!(sheets == 1, "a short article takes {sheets} sheets");
    Ok(())
}

fn a_page_that_prints_itself_is_prepared_too(session: &mut Session) -> Outcome {
    let tab = session.show(
        "/prints-itself",
        "<h1>An article</h1><script>
        onclick = () => { print(); document.title = 'printed'; }</script>",
    )?;
    session.click(tab, 50.0, 50.0);
    // The page goes on while it is laid out.
    session.title(tab, "printed")?;
    ready_to_print(session, tab)?;
    Ok(())
}

fn a_page_opened_to_be_printed_closes_afterwards(session: &mut Session) -> Outcome {
    let receipt = "<h1>Receipt</h1><script>
        let calls = [];
        onbeforeprint = () => calls.push('before');
        onafterprint = () => { calls.push('after'); document.title = calls.join(' '); };
        onload = () => { print(); close(); };</script>";
    let url = session.server.page("/receipt", receipt);
    let opener = "<script>onclick = () => open('/receipt')</script>";
    let tab = session.show("/order", opener)?;
    session.click(tab, 50.0, 50.0);
    session.event("a new page", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })?;
    let popup = session.open(&url);
    // Laid out once, and told so once.
    session.title(popup, "before after")?;
    ready_to_print(session, popup)?;
    wish_to_close(session, popup)
}

fn wish_to_close(session: &mut Session, page: TabId) -> Outcome {
    session.event("the wish to be closed", |event| {
        matches!(event, EngineEvent::ClosedByPage { tab } if *tab == page).then_some(())
    })
}

/// How sites print a bill: from a frame nobody sees, removed at once. What scripts and the user
/// did to it is on paper as well: here, three sheets take a rule added by a script, a box ticked
/// by the user and a style sheet found next to the frame.
fn a_frame_that_prints_itself_leaves_the_rest_of_the_page_out(session: &mut Session) -> Outcome {
    let css = Response::of("text/css", "#c { break-after: page }");
    session.publish("/bills/bill.css", css);
    let bill = "<link rel=stylesheet href=bill.css><style id=s></style>
        <input type=checkbox id=box><p id=a>1</p><p id=b>2</p><p id=c>3</p><p>4</p>
        <script>s.sheet.insertRule('#a { break-after: page }');
        s.sheet.insertRule(':checked ~ #b { break-after: page }');
        box.checked = true;
        onafterprint = () => parent.document.title = 'printed';</script>";
    session.server.page("/bills/1", bill);
    let html = "<p>the page itself, on one sheet</p>
        <iframe src='/bills/1' style='display:none'></iframe>
        <script>onclick = () => { frames[0].print(); document.querySelector('iframe').remove(); }
        </script>";
    let tab = session.show("/prints-a-frame", html)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "printed")?;
    let sheets = ready_to_print(session, tab)?;
    ensure!(sheets == 4, "the bill takes {sheets} sheets");
    Ok(())
}

fn a_window_written_printed_and_closed_at_once_is_prepared(session: &mut Session) -> Outcome {
    let html = "<script>onclick = () => {
        const paper = open('', 'paper', 'width=400,height=400');
        paper.document.write('<p style=\"break-after:page\">one</p><p>two</p>');
        paper.document.close();
        paper.print();
        paper.close();
    }</script>";
    let tab = session.show("/writes-a-window", html)?;
    session.click(tab, 50.0, 50.0);
    let url = session.event("a new page", |event| match event {
        EngineEvent::OpenRequested { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    let popup = session.open(&url);
    let sheets = ready_to_print(session, popup)?;
    ensure!(sheets == 2, "the window takes {sheets} sheets");
    wish_to_close(session, popup)
}

fn a_frame_of_another_site_cannot_print_unasked(session: &mut Session) -> Outcome {
    session.server.page(
        "/ad",
        "<script>print(); parent.postMessage('asked', '*')</script>",
    );
    let frame = session.server.address("localhost", "/ad");
    let html = format!(
        "<iframe src='{frame}'></iframe>
        <script>onmessage = event => document.title = event.data</script>"
    );
    let tab = session.show("/with-ad", &html)?;
    session.title(tab, "asked")?;
    session.never("a page on paper", |event| {
        matches!(event, EngineEvent::PrintReady { .. }).then_some(())
    })
}

const TEXT: &str = "<p>one fish, two fish</p><p style='margin-top:3000px'>red Fish, blue bird</p>";

fn found(session: &mut Session, wanted: (u32, u32)) -> Outcome {
    session.event(&format!("result {wanted:?}"), |event| {
        matches!(event, EngineEvent::FindProgress { current, total, .. } if (*current, *total) == wanted)
            .then_some(())
    })
}

fn find(session: &mut Session, tab: TabId, query: &str, forward: bool, next: bool) {
    session.request(EngineRequest::Find {
        tab,
        query: query.into(),
        forward,
        next,
    });
}

fn words_are_found_and_counted(session: &mut Session) -> Outcome {
    let tab = session.show("/find", TEXT)?;
    find(session, tab, "fish", true, false);
    found(session, (1, 3))?;
    find(session, tab, "whale", true, false);
    found(session, (0, 0))?;
    session.request(EngineRequest::StopFinding { tab });
    Ok(())
}

fn a_word_typed_letter_by_letter_stays_on_its_first_result(session: &mut Session) -> Outcome {
    let tab = session.show("/find-typed", TEXT)?;
    for word in ["fi", "fis", "fish"] {
        find(session, tab, word, true, false);
        found(session, (1, 3))?;
    }
    session.request(EngineRequest::StopFinding { tab });
    Ok(())
}

fn the_last_words_count_however_fast_they_were_typed(session: &mut Session) -> Outcome {
    let html = "<p>A long page about boats and whales.</p>".repeat(3000);
    let tab = session.show("/find-fast", &format!("{html}{TEXT}"))?;
    for word in ["b", "bo", "boa", "boat", "r", "re", "red fish"] {
        find(session, tab, word, true, false);
    }
    found(session, (1, 1))?;
    for word in ["w", "wh", "wha", "whaling"] {
        find(session, tab, word, true, false);
    }
    found(session, (0, 0))?;
    find(session, tab, "fish", true, false);
    find(session, tab, "fish", true, true);
    find(session, tab, "fish", true, true);
    find(session, tab, "fish", false, true);
    found(session, (2, 3))?;
    session.request(EngineRequest::StopFinding { tab });
    Ok(())
}

fn words_are_found_again_after_a_search_was_closed(session: &mut Session) -> Outcome {
    let html =
        format!("{TEXT}<script>onscroll = () => document.title = `at ${{scrollY > 0}}`</script>");
    let tab = session.show("/find-again", &html)?;
    find(session, tab, "fish", true, false);
    found(session, (1, 3))?;
    session.request(EngineRequest::StopFinding { tab });
    find(session, tab, "blue bird", true, false);
    found(session, (1, 1))?;
    session.title(tab, "at true")?;
    session.request(EngineRequest::StopFinding { tab });
    Ok(())
}

fn the_next_result_can_be_asked_for(session: &mut Session) -> Outcome {
    let html = format!("{TEXT}<script>onscroll = () => document.title = 'scrolled'</script>");
    let tab = session.show("/find-next", &html)?;
    find(session, tab, "fish", true, false);
    found(session, (1, 3))?;
    find(session, tab, "fish", true, true);
    found(session, (2, 3))?;
    find(session, tab, "fish", true, true);
    found(session, (3, 3))?;
    session.title(tab, "scrolled")?;
    find(session, tab, "fish", false, true);
    found(session, (2, 3))?;
    session.request(EngineRequest::StopFinding { tab });
    Ok(())
}
