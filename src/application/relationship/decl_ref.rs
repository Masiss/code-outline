//! Internal declaration-view abstraction shared by full and compact active
//! relationship extraction. Full snapshots own names/signatures; compact active
//! extraction keeps only spans/kinds/flags and derives names from source.

use crate::application::types::ByteRange;

use super::types::RelationshipDeclaration;

pub(in crate::application::relationship) trait DeclarationRef {
    fn name_range(&self) -> ByteRange;
    fn range(&self) -> ByteRange;
    fn signature_range(&self) -> ByteRange;
    fn parent(&self) -> Option<u32>;
    fn member(&self) -> bool;
    fn set_parent(&mut self, parent: Option<u32>);
    fn name<'a>(&'a self, source: &'a str) -> &'a str;
    fn full_declarations(declarations: &[Self]) -> Option<&[RelationshipDeclaration]>
    where
        Self: Sized,
    {
        let _ = declarations;
        None
    }
}

impl DeclarationRef for RelationshipDeclaration {
    fn name_range(&self) -> ByteRange {
        self.name_range
    }
    fn range(&self) -> ByteRange {
        self.range
    }
    fn signature_range(&self) -> ByteRange {
        self.signature_range
    }
    fn parent(&self) -> Option<u32> {
        self.parent
    }
    fn member(&self) -> bool {
        self.member
    }
    fn set_parent(&mut self, parent: Option<u32>) {
        self.parent = parent;
    }
    fn name<'a>(&'a self, _source: &'a str) -> &'a str {
        self.name.as_str()
    }
    fn full_declarations(declarations: &[Self]) -> Option<&[RelationshipDeclaration]> {
        Some(declarations)
    }
}
