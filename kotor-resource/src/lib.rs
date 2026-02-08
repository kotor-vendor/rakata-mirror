#![forbid(unsafe_code)]
#![allow(clippy::module_name_repetitions)]

pub mod detect;
pub mod resource_identifier;
pub mod resource_type;

pub use detect::detect_resource_type;
pub use resource_identifier::ResourceIdentifier;
pub use resource_type::ResourceType;
