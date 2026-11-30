//! Resource-records domain and standalone command entry point.
mod batch;
mod byte_copy;
mod cli;
mod eagle;
mod graph;
mod markdown_write;
mod model;
mod parsing;
mod projection;
mod validation;
pub fn main_entry() -> i32 {
    cli::main_entry()
}
