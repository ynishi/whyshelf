//! Reading back the content a file had, by the address an approval kept.

use whyshelf_core::domain::shelf::artifact::ContentAddress;
use whyshelf_core::domain::shelf::store::StoreAnswer;

use super::{ArtifactError, FileSpace};

impl FileSpace {
    /// The content a file had at `address`, or why it is not read back: nothing kept
    /// (Git holds no such blob, as for a file never added; outside a repository; no
    /// git), held back (it is larger than the most bytes of a file a reading reads),
    /// or a store Git cannot read (the repository, or that object), in Git's words.
    pub async fn read_back(
        &self,
        address: &ContentAddress,
    ) -> Result<StoreAnswer<Vec<u8>>, ArtifactError> {
        let cap = usize::try_from(self.lister.max_file()).unwrap_or(usize::MAX);
        Ok(self.git.read_blob_within(address, cap).await?.into_store())
    }
}
