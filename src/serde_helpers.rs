//! Shared serde helpers for ISO-8601 date formatting.

pub(crate) mod opt_iso_date {
    use serde::{Serializer, ser::Error};
    use time::Date;
    use time::format_description::well_known::Iso8601;

    // Serde's `with` contract requires `&Option<T>` by reference.
    #[expect(clippy::ref_option, clippy::trivially_copy_pass_by_ref)]
    pub fn serialize<S>(value: &Option<Date>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(date) => {
                let formatted = date.format(&Iso8601::DATE).map_err(S::Error::custom)?;
                serializer.serialize_str(&formatted)
            }
            None => serializer.serialize_none(),
        }
    }
}

pub(crate) mod iso_date {
    use serde::{Serializer, ser::Error};
    use time::Date;
    use time::format_description::well_known::Iso8601;

    // Serde's `with` contract requires `&Date` by reference.
    #[expect(clippy::trivially_copy_pass_by_ref)]
    pub fn serialize<S>(value: &Date, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let formatted = value.format(&Iso8601::DATE).map_err(S::Error::custom)?;
        serializer.serialize_str(&formatted)
    }
}
