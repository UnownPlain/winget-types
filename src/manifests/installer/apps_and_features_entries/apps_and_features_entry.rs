use core::fmt;

use super::DisplayVersion;
#[cfg(feature = "std")]
use crate::utils::name_normalization::{normalize_name, normalize_publisher};
use crate::{BoundedString, Manifest, installer::InstallerType, locale::DefaultLocaleManifest};

/// The values that Windows Apps & Features shows for an installed package.
///
/// WinGet uses them to match a package that's installed to its manifest.
#[derive(Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "PascalCase"))]
pub struct AppsAndFeaturesEntry {
    /// The package name as it appears in Apps and Features.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub display_name: Option<BoundedString<256>>,

    /// The publisher as it appears in Apps and Features.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub publisher: Option<BoundedString<256>>,

    /// The version as it appears in Apps and Features.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "super::display_version::deserialize_blank_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub display_version: Option<DisplayVersion>,

    /// The product code of the installed package.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub product_code: Option<BoundedString<255>>,

    /// The upgrade code of the installed package, shared by its versions.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub upgrade_code: Option<BoundedString<255>>,

    /// The type of installer the entry was installed with.
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            deserialize_with = "crate::utils::deserialize_empty_as_none",
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub installer_type: Option<InstallerType>,
}

impl AppsAndFeaturesEntry {
    /// Returns `true` if all the `AppsAndFeatureEntry` fields are `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use winget_types::installer::{AppsAndFeaturesEntry, InstallerType};
    /// assert!(AppsAndFeaturesEntry::default().is_empty());
    ///
    /// let arp_entry = AppsAndFeaturesEntry {
    ///     installer_type: Some(InstallerType::Burn),
    ///     ..AppsAndFeaturesEntry::default()
    /// };
    /// assert!(!arp_entry.is_empty());
    /// ```
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.display_name.is_none()
            && self.publisher.is_none()
            && self.display_version.is_none()
            && self.product_code.is_none()
            && self.upgrade_code.is_none()
            && self.installer_type.is_none()
    }

    /// Removes values that are equivalent to their respective value in the default locale manifest.
    ///
    /// With the `std` feature enabled, display names and publishers are compared using
    /// winget-cli's respective normalization algorithms. Without `std`, they are compared exactly.
    ///
    /// `AppsAndFeaturesEntry` field -> default locale field:
    /// - Display name -> Package name
    /// - Publisher -> Publisher
    /// - Display version -> Package version
    pub fn deduplicate(&mut self, default_locale_manifest: &DefaultLocaleManifest) {
        if self.display_name.as_deref().is_some_and(|display_name| {
            #[cfg(feature = "std")]
            {
                display_name == default_locale_manifest.package_name.as_str()
                    || normalize_name(display_name)
                        == normalize_name(default_locale_manifest.package_name.as_str())
            }
            #[cfg(not(feature = "std"))]
            {
                display_name == default_locale_manifest.package_name.as_str()
            }
        }) {
            self.display_name = None;
        }

        if self.publisher.as_deref().is_some_and(|publisher| {
            #[cfg(feature = "std")]
            {
                publisher == default_locale_manifest.publisher.as_str()
                    || normalize_publisher(publisher)
                        == normalize_publisher(default_locale_manifest.publisher.as_str())
            }
            #[cfg(not(feature = "std"))]
            {
                publisher == default_locale_manifest.publisher.as_str()
            }
        }) {
            self.publisher = None;
        }

        if self
            .display_version
            .as_ref()
            .is_some_and(|display_version| {
                display_version.inner() == default_locale_manifest.package_version()
            })
        {
            self.display_version = None;
        }
    }
}

impl fmt::Debug for AppsAndFeaturesEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppsAndFeaturesEntry")
            .field("DisplayName", &self.display_name)
            .field("Publisher", &self.publisher)
            .field("DisplayVersion", &self.display_version)
            .field("ProductCode", &self.product_code)
            .field("UpgradeCode", &self.upgrade_code)
            .field("InstallerType", &self.installer_type)
            .finish()
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    fn default_locale(publisher: &str) -> DefaultLocaleManifest {
        DefaultLocaleManifest::new(
            "Example.Product".parse().unwrap(),
            "1.0".parse().unwrap(),
            "en-US".parse().unwrap(),
            publisher.parse().unwrap(),
            "Example Product".parse().unwrap(),
            "MIT".parse().unwrap(),
            "An example product".parse().unwrap(),
        )
    }

    #[rstest::rstest]
    #[case("dataflare", "Dataflare", true)]
    #[case("Example LLC Tools", "Example", true)]
    #[case("Other Publisher", "Example", false)]
    #[case("Example Tools", "Example", false)]
    fn deduplicate_compares_normalized_publishers(
        #[case] arp_publisher: &str,
        #[case] locale_publisher: &str,
        #[case] equivalent: bool,
    ) {
        let mut entry = AppsAndFeaturesEntry {
            publisher: Some(arp_publisher.parse().unwrap()),
            product_code: Some("{PRODUCT-CODE}".parse().unwrap()),
            ..Default::default()
        };
        entry.deduplicate(&default_locale(locale_publisher));
        assert_eq!(
            entry.publisher.as_deref(),
            (!equivalent).then_some(arp_publisher)
        );
        assert_eq!(entry.product_code.as_deref(), Some("{PRODUCT-CODE}"));
    }

    #[rstest::rstest]
    #[case("Example Product version 2.1.7", true)]
    #[case("Example Product (Preview) arm64", true)]
    #[case("Different Product", false)]
    fn deduplicate_compares_normalized_display_names(
        #[case] display_name: &str,
        #[case] equivalent: bool,
    ) {
        let mut entry = AppsAndFeaturesEntry {
            display_name: Some(display_name.parse().unwrap()),
            product_code: Some("{PRODUCT-CODE}".parse().unwrap()),
            ..Default::default()
        };
        entry.deduplicate(&default_locale("Example"));
        assert_eq!(
            entry.display_name.as_deref(),
            (!equivalent).then_some(display_name)
        );
        assert_eq!(entry.product_code.as_deref(), Some("{PRODUCT-CODE}"));
    }
}
