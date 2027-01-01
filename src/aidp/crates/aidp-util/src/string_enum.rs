/// Declares a unit-variant enum whose labels are written once; the caller writes the derives (a serde one is required).
/// `via name` renames `as_str`; `("label", Error)` adds a `parse` that trims and ignores case. `from_label` is exact.
#[macro_export]
macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident ($label:literal, $error:ty) {
            $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)?
        }
    ) => {
        $crate::string_enum! {
            $(#[$meta])*
            $vis enum $name {
                $($(#[$variant_meta])* $variant = $text),+
            }
        }

        impl $name {
            /// Parses the stored spelling, ignoring case and surrounding blanks.
            pub fn parse(raw: &str) -> ::core::result::Result<Self, $error> {
                Self::from_label(&raw.trim().to_lowercase()).ok_or_else(|| {
                    <$error>::from($crate::unknown_variant::UnknownVariant {
                        label: $label,
                        value: raw.to_string(),
                        expected: Self::LABELS,
                    })
                })
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)?
        }
    ) => {
        $crate::string_enum! {
            $(#[$meta])*
            $vis enum $name via as_str {
                $($(#[$variant_meta])* $variant = $text),+
            }
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident via $accessor:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                #[serde(rename = $text)]
                $variant,
            )+
        }

        impl $name {
            /// Every variant, in declaration order.
            pub const ALL: [Self; [$($text),+].len()] = [$(Self::$variant),+];

            /// The spelling of every variant, in declaration order.
            pub const LABELS: &'static [&'static str] = &[$($text),+];

            /// The stored and displayed spelling.
            pub const fn $accessor(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            /// The variant spelled exactly `text`; aliases are not read.
            pub fn from_label(text: &str) -> ::core::option::Option<Self> {
                match text {
                    $($text => ::core::option::Option::Some(Self::$variant),)+
                    _ => ::core::option::Option::None,
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                formatter.write_str(self.$accessor())
            }
        }
    };
}
