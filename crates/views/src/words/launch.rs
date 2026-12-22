//! What is said when the browser cannot run, in a window of the system.

use super::words;

words! {
    launch_refused => "Solstice cannot start" | "Solstice ne peut pas démarrer";
    launch_stopped => "Solstice had to stop" | "Solstice a dû s’arrêter";
    launch_no_home =>
        "Your account has no home folder, where Solstice keeps its data."
        | "Votre compte n’a pas de dossier personnel, où Solstice garde ses données.";
    launch_data(reason: &str, folder: &str) =>
        "Your data cannot be used: {reason}.\n\nIt is in {folder}."
        | "Vos données ne peuvent pas être utilisées\u{a0}: {reason}.\n\nElles sont dans {folder}.";
    launch_busy =>
        "Another Solstice uses the same data and does not answer. Wait for it to end, or stop it, then try again."
        | "Un autre Solstice utilise les mêmes données et ne répond pas. Attendez qu’il se termine, ou arrêtez-le, puis réessayez.";
    launch_busy_process(number: u32) =>
        "Another Solstice (process {number}) uses the same data and does not answer. Wait for it to end, or stop it, then try again."
        | "Un autre Solstice (processus {number}) utilise les mêmes données et ne répond pas. Attendez qu’il se termine, ou arrêtez-le, puis réessayez.";
    launch_desktop(reason: &str) =>
        "The screen cannot be reached: {reason}"
        | "L’écran n’est pas accessible\u{a0}: {reason}";
    launch_engine(reason: &str) =>
        "Chromium, which shows the pages, did not start: {reason}"
        | "Chromium, qui affiche les pages, n’a pas démarré\u{a0}: {reason}";
}
