-- tesouro direto titles have no ticker, only a name such as Tesouro Selic 2031
create unique index asset_public_name on asset (name) where user_id is null and ticker is null;
