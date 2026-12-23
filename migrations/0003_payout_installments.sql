-- companies pay one announcement in equal installments, told apart only by the day of payment
alter table payout
    drop constraint payout_asset_id_kind_record_date_per_unit_key,
    add unique nulls not distinct (asset_id, kind, record_date, pay_date, per_unit);
