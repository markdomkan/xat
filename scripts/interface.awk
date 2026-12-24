# Prints what the apps can see of a Rust file: the items exported with UniFFI, without comments or
# function bodies. scripts/check.sh compares it before and after a change. It relies on rustfmt, which
# the checks enforce: an item closes with a `}` in the first column.
/^[[:space:]]*\/\// { next }
/^#\[uniffi::|^#\[derive\(.*uniffi::/ { pending = 1; object = /uniffi::Object/; print; next }
pending && /^#/ { print; next }
pending {
    pending = 0
    # The fields of an object are private.
    if (object) { print; next }
    block = /^(pub )?impl/ ? "impl" : /^(pub )?(async )?fn/ ? "fn" : "type"
    if (block == "fn") signature = 1
}
block == "type" { print; if (/^}/ || /;$/) block = ""; next }
block == "impl" && /^}/ { block = ""; next }
block == "impl" && /^    (#\[|(pub )?(async )?fn)/ { print; if (/fn /) signature = !/\{( *\})?$/; next }
block == "impl" && /^(pub )?impl/ { print; next }
signature { print; if (/\{( *\})?$/) { signature = 0; if (block == "fn") block = "" } }
