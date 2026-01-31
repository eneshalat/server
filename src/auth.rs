use crate::models::DecryptionRequest;
use ethers::prelude::*;
use std::str::FromStr;
use std::sync::Arc;

// Interface for PromptStore
abigen!(
    PromptStore,
    r#"[
        function checkLicense(uint256 listingId, address buyer) external view returns (bool)
    ]"#
);

const MONAD_RPC: &str = "https://testnet-rpc.monad.xyz";
// Using the address provided by user or environment
const CONTRACT_ADDRESS_DEFAULT: &str = "0xeC1689060B7B5034Ab0f596E18dd0570FF7334b2";

pub async fn verify_request(req: &DecryptionRequest) -> Result<String, String> {
    // 1. Verify Timestamp (prevent replay attacks, e.g. 5 min window)
    let now = chrono::Utc::now().timestamp();
    if (now - req.timestamp).abs() > 300 {
        return Err("Request expired".to_string());
    }

    // 2. Reconstruct Message: "Request decryption key for listing {id} at {timestamp}"
    let message = format!(
        "Request decryption key for listing {} at {}",
        req.listing_id, req.timestamp
    );

    // 3. Recover Address from Signature
    let signature = Signature::from_str(&req.signature)
        .map_err(|e| format!("Invalid signature format: {}", e))?;

    let address = signature
        .recover(message)
        .map_err(|e| format!("Signature recovery failed: {}", e))?;

    Ok(format!("{:?}", address))
}

pub async fn check_on_chain_license(listing_id: i64, buyer_address: &str) -> Result<bool, String> {
    let provider =
        Provider::<Http>::try_from(MONAD_RPC).map_err(|e| format!("RPC error: {}", e))?;
    let client = Arc::new(provider);

    let contract_addr_str =
        std::env::var("CONTRACT_ADDRESS").unwrap_or(CONTRACT_ADDRESS_DEFAULT.to_string());
    let address = Address::from_str(&contract_addr_str)
        .map_err(|e| format!("Invalid contract address: {}", e))?;

    let contract = PromptStore::new(address, client);

    let buyer =
        Address::from_str(buyer_address).map_err(|e| format!("Invalid buyer address: {}", e))?;

    // Call checkLicense(uint256, address)
    // listing_id is i64, cast to U256
    let id = U256::from(listing_id);

    let has_license = contract
        .check_license(id, buyer)
        .call()
        .await
        .map_err(|e| format!("Contract call failed: {}", e))?;

    Ok(has_license)
}
