//! Wave 6, lane FX: drawn sound words, one mesh, at most 96 glyphs, one draw. The node is registered in render.rs between the
//! ink pass and the flash overlay (Grade, Ink, Letter, Flash, FXAA). Empty since gate 6.0: it records nothing.
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::render_graph::{NodeRunError, RenderGraphContext, RenderLabel, ViewNode};
use bevy::render::renderer::RenderContext;

pub struct LetterPassPlugin;

impl Plugin for LetterPassPlugin {
    fn build(&self, _app: &mut App) {}
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
pub struct LetterLabel;

#[derive(Default)]
pub struct LetterNode;

impl ViewNode for LetterNode {
    type ViewQuery = ();
    fn run(&self, _graph: &mut RenderGraphContext, _ctx: &mut RenderContext, _item: QueryItem<Self::ViewQuery>, _world: &World) -> Result<(), NodeRunError> {
        Ok(())
    }
}
