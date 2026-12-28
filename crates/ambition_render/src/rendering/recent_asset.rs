use bevy::asset::{Asset, Assets, Handle};

/// Hold a derived asset through a short gap in use.
pub(in crate::rendering) struct RecentAsset<A: Asset> {
    handle: Handle<A>,
    used: bool,
}

impl<A: Asset> RecentAsset<A> {
    pub(in crate::rendering) fn new(asset: A, assets: &mut Assets<A>) -> Self {
        Self { handle: assets.add(asset), used: true }
    }

    pub(in crate::rendering) fn get(&mut self) -> Handle<A> {
        self.used = true;
        self.handle.clone()
    }

    /// Keep the asset if a draw used it since the last pass.
    pub(in crate::rendering) fn retain(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }
}
