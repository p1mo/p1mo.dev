/// sqlx helper to trust raw sql querys using [sqlx::AssertSqlSafe<String>]
pub fn trusted_sql(sql: impl Into<String>) -> sawe::sqlx::AssertSqlSafe<String> {
    sawe::sqlx::AssertSqlSafe(sql.into())
}

/// splits content by ";" into seperate queries and skippes comments.
pub fn split_sql_queries(sql: &str) -> Vec<String> {
    let mut queries = Vec::new();
    let mut current = String::new();

    let mut chars = sql.chars().peekable();

    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while let Some(c) = chars.next() {
        let next = chars.peek().copied();

        // Single-line comment
        if in_line_comment {
            if c == '\n' {
                in_line_comment = false;
                current.push(c);
            }
            continue;
        }

        // Multi-line comment
        if in_block_comment {
            if c == '*' && next == Some('/') {
                chars.next();
                in_block_comment = false;
            }
            continue;
        }

        // Inside single-quoted string
        if in_single_quote {
            current.push(c);

            if c == '\'' {
                if next == Some('\'') {
                    current.push(chars.next().unwrap());
                } else {
                    in_single_quote = false;
                }
            } else if c == '\\' && next.is_some() {
                current.push(chars.next().unwrap());
            }

            continue;
        }

        // Inside double-quoted identifier
        if in_double_quote {
            current.push(c);

            if c == '"' {
                if next == Some('"') {
                    current.push(chars.next().unwrap());
                } else {
                    in_double_quote = false;
                }
            }

            continue;
        }

        // Start comments
        if c == '-' && next == Some('-') {
            chars.next();
            in_line_comment = true;
            continue;
        }

        if c == '/' && next == Some('*') {
            chars.next();
            in_block_comment = true;
            continue;
        }

        // Start quoted strings
        if c == '\'' {
            in_single_quote = true;
            current.push(c);
            continue;
        }

        if c == '"' {
            in_double_quote = true;
            current.push(c);
            continue;
        }

        // Statement separator
        if c == ';' {
            let query = current.trim();

            if !query.is_empty() {
                queries.push(query.to_string());
            }

            current.clear();
            continue;
        }

        current.push(c);
    }

    // Remaining query without trailing semicolon
    let remaining = current.trim();

    if !remaining.is_empty() {
        queries.push(remaining.to_string());
    }

    queries
}