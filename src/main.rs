mod auth;
mod crypto;
mod db;
mod handlers;
mod models;
mod openai;

use actix_cors::Cors;
use actix_web::{middleware, web, App, HttpServer};

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Load environment variables from .env file
    dotenv::dotenv().ok();

    println!("Initializing database...");
    let pool = db::init_db().expect("Failed to initialize database");
    println!("Database initialized successfully!");

    println!("Starting server on http://localhost:3000");

    HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allow_any_method()
            .allow_any_header()
            .max_age(3600);

        App::new()
            .app_data(web::Data::new(pool.clone()))
            .wrap(cors)
            .wrap(middleware::Logger::default())
            .route("/api/prompts", web::post().to(handlers::create_prompt))
            .route("/api/prompts", web::get().to(handlers::list_all_prompts))
            .route("/api/prompts/{id}", web::get().to(handlers::get_prompt))
            .route(
                "/api/prompts/{id}/encrypted",
                web::get().to(handlers::get_encrypted),
            )
            .route(
                "/api/prompts/decrypt",
                web::post().to(handlers::request_decryption),
            )
            .route(
                "/api/prompts/{id}/contract",
                web::put().to(handlers::update_contract_id),
            )
    })
    .bind(("127.0.0.1", 3000))?
    .run()
    .await
}
