//use ts_rs::TS;

pub mod error;
pub mod frontend_native;
pub mod frontend_types;

pub trait ToBackend<B> {
    type OutputType;
    fn to_backend(&self) -> Self::OutputType;
}

pub trait ToFrontend<F> {
    type OutputType;
    fn to_frontend(&self) -> Self::OutputType;
}

pub trait ApplyFrontend<F> {
    type OutputType;
    fn apply_frontend(&mut self, frontend_type: F) -> Self::OutputType;
}
