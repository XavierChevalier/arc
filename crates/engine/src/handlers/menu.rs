use crate::page::Page;
use crate::strings::{list, non_empty, owned};
use cef::{
    Browser, CefStringList, ContextMenuHandler, ContextMenuParams, Frame, ImplContextMenuHandler,
    ImplContextMenuParams, ImplMenuModel, MenuModel, WrapContextMenuHandler, rc::Rc,
    wrap_context_menu_handler,
};
use solstice_application::ports::engine::{ContextTarget, EngineEvent};
use solstice_domain::geometry::Point;
use std::sync::Arc;

wrap_context_menu_handler! {
    pub(crate) struct Menu {
        page: Arc<Page>,
    }

    impl ContextMenuHandler {
        /// Reports what the menu is about; an emptied menu is never shown.
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            if let Some(model) = model {
                model.clear();
            }
            if let Some(params) = params {
                let target = target(params);
                self.page.report(|tab| EngineEvent::ContextMenu { tab, target });
            }
        }
    }
}

fn target(params: &ContextMenuParams) -> ContextTarget {
    let mut suggestions = CefStringList::new();
    params.dictionary_suggestions(Some(&mut suggestions));
    let image = (params.has_image_contents() == 1).then(|| owned(&params.source_url()));
    ContextTarget {
        position: Point::new(params.xcoord() as f32, params.ycoord() as f32),
        link: non_empty(owned(&params.link_url())),
        image: image.and_then(non_empty),
        selection: non_empty(owned(&params.selection_text())),
        editable: params.is_editable() == 1,
        misspelled: non_empty(owned(&params.misspelled_word())),
        spelling_suggestions: list(Some(&mut suggestions)),
    }
}
