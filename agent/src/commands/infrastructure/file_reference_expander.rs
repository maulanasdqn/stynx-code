use stynx_core::errors::AppResult;
use crate::commands::application::expand_file_references;
use crate::commands::domain::InputPreprocessor;

pub struct FileReferenceExpander;

impl InputPreprocessor for FileReferenceExpander {
    fn expand(&self, input: &str) -> AppResult<String> {
        Ok(expand_file_references(input))
    }
}
