from fastapi import FastAPI

from billing.invoices import router

app = FastAPI()
app.include_router(router, prefix="/billing")


@app.get("/health")
def health() -> str:
    return "ok"
