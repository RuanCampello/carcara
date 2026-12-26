alter table company
    -- companies that hold its shares
    add column corporate_investors int,
    -- funds, banks and the like
    add column institutional_investors int;

-- these files are read again, as only the people were kept
delete from report_file where name like 'fre%';
