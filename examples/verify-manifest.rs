use rune_base64::STANDARD;
use rune_json::Node;
use rune_update::{
    model::Checksum,
    trust::{TargetSigningMeta, target_signing_message, verify_signature_strict},
};
use std::{env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [path, key] = args.as_slice() else {
        return Err("Usage: verify-manifest <latest.json> <public key in standard Base64>".into());
    };
    let key: [u8; 32] = STANDARD
        .decode(key.trim())?
        .try_into()
        .map_err(|_| "the public key must have 32 bytes")?;
    let body = fs::read_to_string(path)?;
    let document = rune_json::parse(&body)?;
    let root = document.root();
    if number(root, "schema")? != 1 {
        return Err("expected schema 1".into());
    }
    let [app, artifact, channel] = ["app", "artifact", "channel"].map(|name| text(root, name));
    let (app, artifact, channel) = (app?, artifact?, channel?);
    let sequence = number(root, "sequence")?;
    let release = field(root, "release")?;
    let version = text(release, "version")?;
    let rollout = release
        .get("rollout_percent")
        .map_or(Some(100), Node::as_u64)
        .ok_or("rollout_percent must be a whole number")?;
    let required = release
        .get("required")
        .map_or(Some(false), Node::as_bool)
        .ok_or("required must be a boolean")?;
    let mut listing =
        format!("{app} {artifact} {channel} {sequence} {version} {rollout} {required}\n");
    let targets = field(release, "targets")?
        .iter_object()
        .ok_or("targets must be an object")?;
    for (target_key, target) in targets {
        if target.get("patches").is_some() {
            return Err(format!("{target_key} has patches").into());
        }
        let (url, size) = (text(target, "url")?, number(target, "size")?);
        let checksum = Checksum::from_hex_sha256(text(target, "sha256")?)?;
        let message = target_signing_message(TargetSigningMeta {
            app,
            artifact,
            channel,
            sequence,
            version,
            target_key,
            size,
            checksum,
        })?;
        verify_signature_strict(&[key], &message, text(target, "signature")?)
            .map_err(|error| format!("{target_key}: {error}"))?;
        listing += &format!("{target_key} {url} {size} {}\n", checksum.to_hex());
    }
    print!("{listing}");
    Ok(())
}

fn field<'a>(node: Node<'a>, name: &str) -> Result<Node<'a>, String> {
    node.get(name).ok_or_else(|| format!("missing {name}"))
}

fn text<'a>(node: Node<'a>, name: &str) -> Result<&'a str, String> {
    let text = field(node, name)?.as_str();
    text.ok_or_else(|| format!("{name} must be a string"))
}

fn number(node: Node<'_>, name: &str) -> Result<u64, String> {
    let number = field(node, name)?.as_u64();
    number.ok_or_else(|| format!("{name} must be a whole number"))
}
