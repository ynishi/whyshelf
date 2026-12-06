//! Reading back the content a document's file had, by the address an approval kept.

use whyshelf_core::domain::shelf::artifact::ContentAddress;
use whyshelf_core::domain::shelf::store::StoreAnswer;

use super::{DocsError, MarkdownDocs};

impl MarkdownDocs {
    /// The content a document's file had at `address`, or why it is not read back:
    /// nothing kept, or a store Git cannot read, in Git's words; an error when Git
    /// could not be run or took too long.
    pub async fn read_back(
        &self,
        address: &ContentAddress,
    ) -> Result<StoreAnswer<Vec<u8>>, DocsError> {
        Ok(self.git.read_blob(address).await?.into_store())
    }
}
