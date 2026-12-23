use thiserror::Error;

use crate::sample::Metrics;

pub trait MetricSource {
    fn read_metrics(&mut self) -> Result<Metrics, SourceError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SourceError {
    #[error("источник показателей недоступен: {0}")]
    Unavailable(String),
    #[error("источник показателей аварийно прервал чтение")]
    Panicked,
}
