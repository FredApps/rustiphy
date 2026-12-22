from fastapi import APIRouter

from billing.users import user_email

router = APIRouter(prefix="/invoices")


@router.get("/{invoice_id}")
def get_invoice(invoice_id: str) -> dict:
    return {"id": invoice_id, "email": user_email("42")}


@router.post("")
def create_invoice(user_id: str) -> dict:
    return {"id": "1", "user": user_id}
