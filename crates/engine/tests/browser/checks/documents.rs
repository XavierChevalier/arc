//! Documents that are not web pages, which Chromium shows with a viewer of its own.

use super::checks;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};

checks![
    a_pdf_is_shown,
    words_are_found_in_a_pdf,
    a_site_cannot_put_pages_of_chromium_in_a_frame,
];

/// A red sheet with a few words.
pub(super) fn sheet() -> Vec<u8> {
    let drawing = "1 0 0 rg 0 0 600 800 re f 0 g BT /F1 24 Tf 72 700 Td (One lantern) Tj \
        0 -60 Td (and another lantern) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R \
            /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{drawing}\nendstream",
            drawing.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut parts = vec!["%PDF-1.4\n".to_owned()];
    let mut places = Vec::new();
    for (object, number) in objects.iter().zip(1..) {
        let start: usize = parts.iter().map(String::len).sum();
        places.push(format!("{start:010} 00000 n \n"));
        parts.push(format!("{number} 0 obj\n{object}\nendobj\n"));
    }
    let start: usize = parts.iter().map(String::len).sum();
    let (places, count) = (places.concat(), objects.len() + 1);
    parts.push(format!(
        "xref\n0 {count}\n0000000000 65535 f \n{places}trailer\n<< /Size {count} /Root 1 0 R >>\n\
        startxref\n{start}\n%%EOF"
    ));
    parts.concat().into_bytes()
}

fn a_pdf_is_shown(session: &mut Session) -> Outcome {
    let sheet = Response::of("application/pdf", sheet());
    let url = session.server.publish("/sheet.pdf", sheet);
    let tab = session.open_in(&url, STORAGE);
    session.picture(tab, "the sheet", |picture| {
        let (x, y) = (picture.width / 2, picture.height * 3 / 4);
        picture.color(x, y) == [255, 0, 0]
    })
}

fn words_are_found_in_a_pdf(session: &mut Session) -> Outcome {
    let sheet = Response::of("application/pdf", sheet());
    let url = session.server.publish("/searched.pdf", sheet);
    let tab = session.open_in(&url, STORAGE);
    session.picture(tab, "the sheet", |picture| {
        picture.color(picture.width / 2, picture.height * 3 / 4) == [255, 0, 0]
    })?;
    session.request(EngineRequest::Find {
        tab,
        query: "lantern".into(),
        forward: true,
        next: false,
    });
    session.event("two results", |event| {
        matches!(event, EngineEvent::FindProgress { total: 2, .. }).then_some(())
    })
}

/// The viewer is one of these pages: it opens for documents, not for whoever asks.
fn a_site_cannot_put_pages_of_chromium_in_a_frame(session: &mut Session) -> Outcome {
    let html = "<title>waiting</title><script>
        const frame = document.createElement('iframe');
        frame.src = 'chrome://version';
        frame.onload = () => {
            try { document.title = frame.contentDocument ? 'nothing came' : 'something came'; }
            catch { document.title = 'something came'; }
        };
        onload = () => { document.body.append(frame);
            setTimeout(() => { if (document.title === 'waiting') document.title = 'nothing came' }, 1500) };
        </script>";
    let tab = session.show("/frames-chromium", html)?;
    let title = session.event("what came of it", |event| match event {
        EngineEvent::TitleChanged { tab: t, title } if *t == tab && title.ends_with("came") => {
            Some(title.clone())
        }
        _ => None,
    })?;
    ensure!(title == "nothing came", "{title}");
    Ok(())
}
