-- what makes a good stock says nothing about a FII, so each class has its own criteria
alter table criterion
    add class asset_class not null,
    add weight integer not null default 1 check (weight between 1 and 10);

-- an asset the user registered goes away with its last trade, whatever was answered about it
alter table answer
    drop constraint answer_asset_id_fkey,
    add foreign key (asset_id) references asset (id) on delete cascade;
