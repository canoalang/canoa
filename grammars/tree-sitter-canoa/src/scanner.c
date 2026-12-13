// Raw text uses a fence of any positive number of backticks. Its contents are opaque.
#include "tree_sitter/parser.h"
#include <string.h>

enum TokenType { RAW_TEXT };
void *tree_sitter_canoa_external_scanner_create(void) { return NULL; }
void tree_sitter_canoa_external_scanner_destroy(void *payload) { (void)payload; }
unsigned tree_sitter_canoa_external_scanner_serialize(void *payload, char *buffer) {
  (void)payload; (void)buffer; return 0;
}
void tree_sitter_canoa_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
  (void)payload; (void)buffer; (void)length;
}
bool tree_sitter_canoa_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid) {
  (void)payload;
  if (!valid[RAW_TEXT]) return false;
  while (lexer->lookahead == ' ' || lexer->lookahead == '\t' || lexer->lookahead == '\r' || lexer->lookahead == '\n')
    lexer->advance(lexer, true);
  char tag[7] = {0};
  unsigned length = 0;
  while (lexer->lookahead >= 'a' && lexer->lookahead <= 'z') {
    if (length == sizeof(tag) - 1) return false;
    tag[length++] = (char)lexer->lookahead;
    lexer->advance(lexer, false);
  }
  if (strcmp(tag, "ts") && strcmp(tag, "rust") && strcmp(tag, "swift") && strcmp(tag, "kotlin")) return false;
  while (lexer->lookahead == ' ' || lexer->lookahead == '\t') lexer->advance(lexer, false);
  unsigned fence = 0;
  while (lexer->lookahead == '`') { ++fence; lexer->advance(lexer, false); }
  if (!fence) return false;
  while (!lexer->eof(lexer)) {
    if (lexer->lookahead == '`') {
      unsigned run = 0;
      while (lexer->lookahead == '`') { ++run; lexer->advance(lexer, false); }
      if (run == fence) break;
    } else lexer->advance(lexer, false);
  }
  lexer->mark_end(lexer);
  lexer->result_symbol = RAW_TEXT;
  return true;
}
