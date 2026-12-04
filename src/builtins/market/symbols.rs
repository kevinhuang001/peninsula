use super::*;

pub(super) fn normalize_assets(assets: Vec<Asset>) -> Vec<Asset> {
    let mut normalized = Vec::new();
    for asset in assets {
        if normalized.len() >= MAX_ASSETS {
            break;
        }
        let Ok(symbol) = normalize_symbol(asset.kind, &asset.symbol) else {
            continue;
        };
        let candidate = Asset {
            kind: asset.kind,
            symbol,
        };
        if !normalized.contains(&candidate) {
            normalized.push(candidate);
        }
    }
    normalized
}

pub(super) fn parse_asset(raw: &str) -> Result<Asset, String> {
    let raw = raw.trim().to_ascii_uppercase();
    if raw.is_empty() {
        return Err("请输入股票代码或加密代码".into());
    }
    if let Some(symbol) = raw.strip_suffix("-USD") {
        return Ok(Asset {
            kind: MarketKind::Crypto,
            symbol: normalize_symbol(MarketKind::Crypto, symbol)?,
        });
    }
    let kind = if is_common_crypto(&raw) {
        MarketKind::Crypto
    } else {
        MarketKind::Stock
    };
    Ok(Asset {
        kind,
        symbol: normalize_symbol(kind, &raw)?,
    })
}

fn normalize_symbol(kind: MarketKind, raw: &str) -> Result<String, String> {
    let symbol = raw.trim().to_ascii_uppercase();
    let valid = match kind {
        MarketKind::Stock => {
            !symbol.is_empty()
                && symbol.len() <= 16
                && symbol
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'^'))
        }
        MarketKind::Crypto => {
            !symbol.is_empty()
                && symbol.len() <= 12
                && symbol.bytes().all(|byte| byte.is_ascii_alphanumeric())
        }
    };
    if valid {
        Ok(symbol)
    } else {
        Err("代码格式无效，请检查后重试".into())
    }
}

fn is_common_crypto(symbol: &str) -> bool {
    matches!(
        symbol,
        "BTC"
            | "ETH"
            | "SOL"
            | "XRP"
            | "BNB"
            | "DOGE"
            | "ADA"
            | "AVAX"
            | "LINK"
            | "DOT"
            | "LTC"
            | "BCH"
            | "TRX"
            | "SHIB"
            | "USDC"
            | "USDT"
            | "TON"
            | "SUI"
            | "UNI"
            | "XLM"
            | "ATOM"
            | "ETC"
            | "NEAR"
            | "APT"
            | "AAVE"
            | "FIL"
    )
}
