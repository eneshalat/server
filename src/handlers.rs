use crate::db::{get_encrypted_content, get_prompt_metadata, insert_prompt, list_prompts, DbPool};
use crate::models::{CreatePromptRequest, PromptListItem, PromptMetadata, PromptResponse};
use crate::{crypto, openai};
use actix_web::{web, HttpResponse, Responder};

pub async fn create_prompt(
    pool: web::Data<DbPool>,
    req: web::Json<CreatePromptRequest>,
) -> impl Responder {
    // 1. Get OpenAI API key from environment
    let api_key = match std::env::var("OPENAI_API_KEY") {
        Ok(key) => key,
        Err(_) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "OpenAI API key not configured"
            }));
        }
    };

    // 2. Call OpenAI to get answers (using raw prompt content)
    let answer1 =
        match openai::get_answer(&api_key, &req.prompt_content, &req.test_case_1_question).await {
            Ok(ans) => ans,
            Err(e) => {
                return HttpResponse::InternalServerError().json(serde_json::json!({
                    "error": format!("OpenAI error (Question 1): {}", e)
                }));
            }
        };

    let answer2 =
        match openai::get_answer(&api_key, &req.prompt_content, &req.test_case_2_question).await {
            Ok(ans) => ans,
            Err(e) => {
                return HttpResponse::InternalServerError().json(serde_json::json!({
                    "error": format!("OpenAI error (Question 2): {}", e)
                }));
            }
        };

    // 3. Encrypt the prompt content on server
    let encryption_result = match crypto::encrypt_content(&req.prompt_content) {
        Ok(result) => result,
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Encryption failed: {}", e)
            }));
        }
    };

    // 4. Insert into database with encrypted content and Q&A
    let id = match insert_prompt(
        &pool,
        &req.prompt_name,
        &req.prompt_description,
        &encryption_result.encrypted_data,
        &req.test_case_1_question,
        &answer1,
        &req.test_case_2_question,
        &answer2,
        &req.prompt_price,
        &encryption_result.key_hex,
        req.category.as_deref().unwrap_or("chatgpt"),
        req.seller.as_deref().unwrap_or("anonymous"),
    ) {
        Ok(id) => id,
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Database error: {}", e)
            }));
        }
    };

    let base_url = "http://localhost:3000";
    let response = PromptResponse {
        id,
        encrypted_content_url: format!("{}/api/prompts/{}/encrypted", base_url, id),
        metadata_url: format!("{}/api/prompts/{}", base_url, id),
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    HttpResponse::Ok().json(response)
}

pub async fn get_prompt(pool: web::Data<DbPool>, path: web::Path<i64>) -> impl Responder {
    let id = path.into_inner();

    let metadata = match get_prompt_metadata(&pool, id) {
        Ok(Some(data)) => data,
        Ok(None) => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "Prompt not found"
            }));
        }
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Database error: {}", e)
            }));
        }
    };

    // metadata.12 is contract_id
    let base_url = "http://localhost:3000";
    let response = PromptMetadata {
        id,
        prompt_name: metadata.0,
        prompt_description: metadata.1,
        test_case_1_question: metadata.2,
        test_case_1_answer: metadata.3,
        test_case_2_question: metadata.4,
        test_case_2_answer: metadata.5,
        prompt_price: metadata.6,
        // aes_key removed
        created_at: metadata.8,
        category: metadata.9,
        seller: metadata.10,
        sales: metadata.11,
        contract_id: metadata.12,
        encrypted_content_url: format!("{}/api/prompts/{}/encrypted", base_url, id),
    };

    HttpResponse::Ok().json(response)
}

pub async fn update_contract_id(
    pool: web::Data<DbPool>,
    path: web::Path<i64>,
    req: web::Json<crate::models::UpdateContractIdRequest>,
) -> impl Responder {
    let id = path.into_inner();

    match crate::db::update_prompt_contract_id(&pool, id, req.contract_id) {
        Ok(_) => HttpResponse::Ok().json(serde_json::json!({"status": "updated"})),
        Err(e) => HttpResponse::InternalServerError().json(serde_json::json!({
            "error": format!("Database error: {}", e)
        })),
    }
}

pub async fn get_encrypted(pool: web::Data<DbPool>, path: web::Path<i64>) -> impl Responder {
    let id = path.into_inner();

    let content = match get_encrypted_content(&pool, id) {
        Ok(Some(data)) => data,
        Ok(None) => {
            return HttpResponse::NotFound().body("Prompt not found");
        }
        Err(e) => {
            return HttpResponse::InternalServerError().body(format!("Database error: {}", e));
        }
    };

    HttpResponse::Ok()
        .content_type("application/octet-stream")
        .append_header((
            "Content-Disposition",
            format!("attachment; filename=\"encrypted_content_{}.bin\"", id),
        ))
        .body(content)
}

pub async fn request_decryption(
    pool: web::Data<DbPool>,
    req: web::Json<crate::models::DecryptionRequest>,
) -> impl Responder {
    // 1. Verify Signature
    let buyer_address = match crate::auth::verify_request(&req).await {
        Ok(addr) => addr,
        Err(e) => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": format!("Signature verification failed: {}", e)
            }));
        }
    };

    // 2. Get Metadata (to find contract_id)
    let metadata = match get_prompt_metadata(&pool, req.listing_id) {
        Ok(Some(data)) => data,
        Ok(None) => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "Prompt not found"
            }));
        }
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Database error: {}", e)
            }));
        }
    };

    // 3. Check License on Chain using CONTRACT_ID
    let contract_id = match metadata.12 {
        Some(cid) => cid,
        None => {
            // If contract_id is missing, we can't verify ownership on chain reliably unless we assume backend_id == contract_id?
            // But we are here precisely because ids don't match.
            return HttpResponse::BadRequest().json(serde_json::json!({
                "error": "Prompt is not linked to smart contract yet"
            }));
        }
    };

    // match contract_id
    match crate::auth::check_on_chain_license(contract_id, &buyer_address).await {
        Ok(has_license) => {
            if !has_license {
                return HttpResponse::Forbidden().json(serde_json::json!({
                    "error": "No valid license found on chain"
                }));
            }
        }
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Blockchain verification failed: {}", e)
            }));
        }
    }

    // metadata.7 is the aes_key
    let response = crate::models::DecryptionResponse {
        aes_key: metadata.7,
    };

    HttpResponse::Ok().json(response)
}

pub async fn list_all_prompts(pool: web::Data<DbPool>) -> impl Responder {
    let prompts = match list_prompts(&pool) {
        Ok(data) => data,
        Err(e) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Database error: {}", e)
            }));
        }
    };

    let result: Vec<PromptListItem> = prompts
        .into_iter()
        .map(
            |(
                id,
                name,
                desc,
                price,
                created,
                category,
                seller,
                sales,
                q1,
                a1,
                q2,
                a2,
                contract_id,
            )| {
                PromptListItem {
                    id,
                    prompt_name: name,
                    prompt_description: desc,
                    prompt_price: price,
                    created_at: created,
                    category,
                    seller,
                    sales,
                    test_case_1_question: q1,
                    test_case_1_answer: a1,
                    test_case_2_question: q2,
                    test_case_2_answer: a2,
                    contract_id,
                }
            },
        )
        .collect();

    HttpResponse::Ok().json(result)
}
