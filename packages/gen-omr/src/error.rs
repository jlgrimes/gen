use thiserror::Error;

#[derive(Error, Debug)]
pub enum OmrError {
    #[error("Failed to load image: {0}")]
    ImageLoadError(String),

    #[error("No staves detected in image")]
    NoStavesDetected,

    #[error("Staff detection error: {0}")]
    StaffDetectionError(String),

    #[error("Classification error: {0}")]
    ClassificationError(String),

    #[error("Assembly error: {0}")]
    AssemblyError(String),
}
