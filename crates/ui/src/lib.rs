//! Declarative UI toolkit.
//!
//! A view is a pure function returning an element tree. The toolkit lays it out, resolves
//! animations, routes input back as plain messages, exposes an accessibility tree, and paints a
//! [`scene::Scene`]: a list of drawing commands that knows nothing about the GPU. Views are
//! therefore testable without a window, and the renderer without a view.

pub mod scene;
