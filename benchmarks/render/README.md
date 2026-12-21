# Render an HTML table

The input is the decimal size `n`, from 0 through 1,000,000. `n` rows (`id`, `name`, `email`, `score`, `active`) are rendered as `<tr>` lines of a table by small functions that write into one buffer (`TextWriter` in Canoa). The `name` and `email` cells and the title are escaped with `html.escape`; one name in ten has `&`, `"`, `<` and `>`, and one in ten has `'`. The digest is the length of the page in characters (all text is ASCII). The references use a hand-written escape with the same algorithm: one scan, the text copied in pieces between the five characters that need an entity.

Scores are integers: the text of a `float` differs between the targets.

The time and memory budgets (testing §12.3) need a run on a qualified host.
