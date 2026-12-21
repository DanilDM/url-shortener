# URL Shortener

Вебсервіс для скорочення довгих посилань. Зареєстрований користувач створює короткі URL і переглядає статистику переходів; перейти за коротким посиланням може будь-хто без реєстрації.

## Team

- Владислав — frontend, QA, task-tracking
- Данило — backend, database, architecture, DevOps

## Tech stack

- Frontend: React + TypeScript + Vite
- Backend: Rust: Axum + Tokio + SQLx
- Database: PostgreSQL

## Start the project

Docker in this repository starts **only PostgreSQL**. `backend/compose.yaml` defines a single service, `db` (`postgres:18`). There is no Dockerfile for the backend, no Dockerfile for the frontend, and no Compose services for those apps. A full start therefore needs Docker, Rust, and Node.js. A machine with only Docker cannot run the API or the UI from this repo.

### What you need installed

- Docker with Compose (starts the database)
- Rust with Cargo, edition 2024 (`backend/Cargo.toml`)
- Node.js and npm (starts the frontend)

### 1. Database

From the repository root:

```bash
cd backend
cp .env.example .env
docker compose up -d
```

On Windows PowerShell, copy the env file with `Copy-Item .env.example .env`.

`backend/.env.example` already matches the Compose database (`dev` / `dev`, database `url-shortener`, port `5432`) and sets the API to `127.0.0.1:3000`. CORS in that file allows the Vite origin `http://localhost:5173`.

Wait until the `db` container is healthy (`docker compose ps`).

The backend uses SQLx compile-time query checks and ships no offline query data (`.sqlx`). The first `cargo run` needs `DATABASE_URL` in the shell **and** the tables from `backend/migrations` already in Postgres. The server applies those migrations on startup, which is too late for the first compile.

Apply the migration files in filename order. Example with Bash:

```bash
export DATABASE_URL=postgresql://dev:dev@localhost:5432/url-shortener
docker compose exec -T db psql -U dev -d url-shortener < migrations/2026101701_create_users.sql
docker compose exec -T db psql -U dev -d url-shortener < migrations/2026101702_create_short_links.sql
docker compose exec -T db psql -U dev -d url-shortener < migrations/2026101703_add_short_links_indexes.sql
docker compose exec -T db psql -U dev -d url-shortener < migrations/2026103101_create_revoked_tokens.sql
```

On Windows PowerShell:

```powershell
$env:DATABASE_URL = "postgresql://dev:dev@localhost:5432/url-shortener"
Get-Content migrations/2026101701_create_users.sql | docker compose exec -T db psql -U dev -d url-shortener
Get-Content migrations/2026101702_create_short_links.sql | docker compose exec -T db psql -U dev -d url-shortener
Get-Content migrations/2026101703_add_short_links_indexes.sql | docker compose exec -T db psql -U dev -d url-shortener
Get-Content migrations/2026103101_create_revoked_tokens.sql | docker compose exec -T db psql -U dev -d url-shortener
```

### 2. Backend

Stay in `backend` (or `cd backend` again). Keep `DATABASE_URL` set in this shell, then:

```bash
cargo run
```

The API listens on `http://127.0.0.1:3000`. OpenAPI JSON is at `/api/v1/openapi.json`. Swagger UI is at `/api/v1/swagger`.

### 3. Frontend

In a second terminal, from the repository root:

```bash
cd frontend
cp .env.example .env
npm install
npm run dev
```

On Windows PowerShell, copy the env file with `Copy-Item .env.example .env`.

`frontend/.env.example` sets `VITE_API_URL=http://localhost:3000/api/v1`. Open the URL Vite prints (usually `http://localhost:5173`).

### Still missing for a 5-minute start

- Compose cannot start the backend or the frontend.
- There is no backend or frontend image to run without installing Rust and Node.js.
- The first backend compile needs a live Postgres schema; this repo has no SQLx offline data and no documented `sqlx` CLI install.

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
