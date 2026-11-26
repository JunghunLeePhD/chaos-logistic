//! Pure 2D RGB rendering and plotting primitives.

pub mod canvas;
pub mod color;
pub mod plot;

pub use canvas::Canvas;
pub use color::{Color, Palette};
pub use plot::{
    draw_baseline, draw_cobweb, draw_diagonal, draw_function, draw_row_at, draw_strip,
};
