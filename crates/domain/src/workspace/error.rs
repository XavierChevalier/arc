use super::{MAX_FAVORITES, MAX_FOLDER_DEPTH, MAX_PANES};
use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, TabId};

/// Why the workspace refused an operation. A refused operation changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    #[error("{0:?} does not exist")]
    UnknownProfile(ProfileId),
    #[error("{0:?} does not exist")]
    UnknownSpace(SpaceId),
    #[error("{0:?} does not exist")]
    UnknownItem(ItemId),
    #[error("{0:?} is not in the archive")]
    NotArchived(TabId),
    #[error("{0:?} exists already")]
    DuplicateTab(TabId),
    #[error("a name cannot be blank")]
    BlankName,
    #[error("the last space cannot be deleted")]
    LastSpace,
    #[error("{0:?} is still used by a space")]
    ProfileInUse(ProfileId),
    #[error("a profile has at most {MAX_FAVORITES} favourites")]
    FavoritesFull,
    #[error("favourites hold tabs only")]
    FavoritesHoldTabsOnly,
    #[error("folders are pinned: they cannot join the items of the day")]
    FolderInToday,
    #[error("a folder cannot go inside itself")]
    FolderInItself,
    #[error("folders nest at most {MAX_FOLDER_DEPTH} levels deep")]
    FolderTooDeep,
    #[error("a folder needs at least one item to wrap")]
    NothingToWrap,
    #[error("{0:?} has no feed")]
    NoFeed(FolderId),
    #[error("a folder cannot be part of a split")]
    FolderInSplit,
    #[error("a split shows at most {MAX_PANES} tabs")]
    SplitFull,
    #[error("a tab cannot be split with itself")]
    SplitWithItself,
    #[error("{0:?} is not part of that split")]
    NotInSplit(TabId),
    #[error("these sizes do not match the panes of the split")]
    InvalidRatios,
    #[error("{0:?} is not kept, so it has no home address")]
    NoHome(TabId),
    #[error("{0:?} is not one of the items of the day")]
    NotInToday(ItemId),
}
