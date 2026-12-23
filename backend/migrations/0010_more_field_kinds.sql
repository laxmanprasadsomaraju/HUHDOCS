-- More placeable PDF field kinds (DocuSeal-style): number, phone and image.
ALTER TABLE signature_fields DROP CONSTRAINT IF EXISTS signature_fields_kind_check;
ALTER TABLE signature_fields ADD CONSTRAINT signature_fields_kind_check
  CHECK (kind IN ('signature','initials','date','text','checkbox','radio','dropdown','attachment','name','email','number','phone','image'));
