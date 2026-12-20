//! Wire DTOs for one scan job: the options, per-target reports, findings, model usage,
//! and the job/progress frames the app's views already render.

mod finding;
mod job;
mod report;
#[cfg(test)]
mod tests;

pub use finding::FindingDto;
pub use job::{ScanJobResponseDto, ScanOptionsDto, ScanSseEventDto};
pub use report::{ItemLocation, ModelUsageDto, ScanReportDto, ScanUsageDto};
