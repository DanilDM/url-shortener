# URL Shortener

Вебсервіс для скорочення довгих посилань. Зареєстрований користувач створює короткі URL і переглядає статистику переходів; перейти за коротким посиланням може будь-хто без реєстрації.

## Team

- Владислав — frontend, QA, task-tracking
- Данило — backend, database, architecture, DevOps

## Tech stack

- Frontend: React + TypeScript + Vite
- Backend: Rust: Axum + Tokio + SQLx
- Database: PostgreSQL

# Frontend

Copy `frontend/.env.example` to `frontend/.env`, then:

```
cd frontend
npm install
npm run dev
```

# Backend

## Launching backend

```
cd backend
docker compose up
cargo run
```

Документацію у форматі OpenAPI можна знайти за `/api/v1/openapi_docs`. (А також Swagger UI за `/api/v1/swagger`)

## Testing

E2E тести:

```
cargo run
cargo test --target-dir target\e2e
```

Перевірка покриття тестами: 

```
cargo run
cargo llvm-cov --lib
```
