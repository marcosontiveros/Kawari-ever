use crate::common::LandData;
use binrw::binrw;

#[cfg(feature = "server")]
use mlua::{UserData, UserDataFields, UserDataMethods};

#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct OwnedHousing {
    /// Your free company estate.
    #[brw(pad_after = 12)] // believe these are always empty?
    pub free_company: LandData,
    /// Your personal estate.
    #[brw(pad_after = 12)]
    pub personal: LandData,
    /// Your free company private chambers.
    #[brw(pad_after = 12)]
    pub private_chambers: LandData, // Inherits ESTATE_HALL_BUILT, TELEPORTABLE and IS_IN_SUBDIVISION from free_company_estate
    /// Your first shared estate.
    #[brw(pad_after = 4)]
    pub first_shared: LandData,
    /// Your second shared estate.
    #[brw(pad_after = 12)]
    pub second_shared: LandData,
    /// Your apartment unit.
    #[brw(pad_after = 12)]
    pub apartment: LandData,
}

impl OwnedHousing {
    pub fn has_no_estates(&self) -> bool {
        self.free_company.is_empty()
            && self.personal.is_empty()
            && self.private_chambers.is_empty()
            && self.first_shared.is_empty()
            && self.second_shared.is_empty()
            && self.apartment.is_empty()
    }
}

#[cfg(feature = "server")]
impl UserData for OwnedHousing {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("free_company", |_, this| Ok(this.free_company));
        fields.add_field_method_get("personal", |_, this| Ok(this.personal));
        fields.add_field_method_get("private_chambers", |_, this| Ok(this.private_chambers));
        fields.add_field_method_get("first_shared", |_, this| Ok(this.first_shared));
        fields.add_field_method_get("second_shared", |_, this| Ok(this.second_shared));
        fields.add_field_method_get("apartment", |_, this| Ok(this.apartment));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("has_no_estates", |_, this, _: ()| Ok(this.has_no_estates()));
    }
}
