use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct CreatePromptRequest {
    pub prompt_name: String,
    pub prompt_description: String,
    pub prompt_content: String, // Raw, unencrypted
    pub test_case_1_question: String,
    pub test_case_2_question: String,
    pub prompt_price: String,
    pub category: Option<String>,
    pub seller: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PromptResponse {
    pub id: i64,
    pub encrypted_content_url: String,
    pub metadata_url: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct PromptMetadata {
    pub id: i64,
    pub prompt_name: String,
    pub prompt_description: String,
    pub test_case_1_question: String,
    pub test_case_1_answer: String,
    pub test_case_2_question: String,
    pub test_case_2_answer: String,
    pub prompt_price: String,
    // aes_key removed - requested via signed message
    pub encrypted_content_url: String,
    pub created_at: String,
    pub category: String,
    pub seller: String,
    pub sales: i64,
    pub contract_id: Option<i64>, // Link to smart contract listing ID
}

#[derive(Debug, Deserialize)]
pub struct UpdateContractIdRequest {
    pub contract_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct DecryptionRequest {
    pub listing_id: i64,
    pub signature: String, // Hex string
    pub timestamp: i64,
}

#[derive(Debug, Serialize)]
pub struct DecryptionResponse {
    pub aes_key: String,
}

#[derive(Debug, Serialize)]
pub struct PromptListItem {
    pub id: i64,
    pub prompt_name: String,
    pub prompt_description: String,
    pub prompt_price: String,
    pub created_at: String,
    pub category: String,
    pub seller: String,
    pub sales: i64,
    pub test_case_1_question: String,
    pub test_case_1_answer: String,
    pub test_case_2_question: String,
    pub test_case_2_answer: String,
    pub contract_id: Option<i64>,
}
