// The text of raw blocks and target attributes, and the contextual words `type` and `test`, and the end of a string with no quote.
#include "tree_sitter/parser.h"
#include <stdlib.h>
#include <string.h>

enum TokenType { RAW_TAG, RAW_FENCE, RAW_CONTENT, ATTRIBUTE_AT, ATTRIBUTE_TAG, ATTRIBUTE_OPEN, ATTRIBUTE_CONTENT, TYPE_WORD, TEST_WORD, STRING_END };
// The part that must come next. It alone selects the opaque tokens, so error recovery cannot start them in other places.
enum Phase { NONE, OPEN_FENCE, CONTENT, CLOSE_FENCE, TAG, PAREN, TEXT };
typedef struct { uint32_t phase, fence; } Scanner;

void *tree_sitter_canoa_external_scanner_create(void) { return calloc(1, sizeof(Scanner)); }
void tree_sitter_canoa_external_scanner_destroy(void *payload) { free(payload); }
unsigned tree_sitter_canoa_external_scanner_serialize(void *payload, char *buffer) {
  memcpy(buffer, payload, sizeof(Scanner));
  return sizeof(Scanner);
}
void tree_sitter_canoa_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
  memset(payload, 0, sizeof(Scanner));
  if (length == sizeof(Scanner)) memcpy(payload, buffer, length);
}

static bool is_word(int32_t c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
}
static void skip_blanks(TSLexer *lexer, bool skip) {
  while (lexer->lookahead == ' ' || lexer->lookahead == '\t') lexer->advance(lexer, skip);
}
// Reads a whole word. A word longer than the buffer gives an empty text.
static void read_word(TSLexer *lexer, char word[12]) {
  unsigned length = 0;
  for (; is_word(lexer->lookahead); lexer->advance(lexer, false))
    if (length < 12) word[length++] = (char)lexer->lookahead;
  word[length < 12 ? length : 0] = 0;
}
static bool one_of(const char *word, const char *const *list) {
  for (; *list; ++list) if (!strcmp(word, *list)) return true;
  return false;
}
static const char *const TARGETS[] = {"ts", "rust", "swift", "kotlin", NULL};
// After the ordinary name `type`, these words continue the expression, the pattern or the head of a `for`.
static const char *const AFTER_NAME[] = {"as", "else", "extends", "from", "if", "in", "instanceof", "is", "of", NULL};

static bool accept(Scanner *scanner, TSLexer *lexer, enum TokenType token, enum Phase next) {
  scanner->phase = next;
  lexer->result_symbol = token;
  return true;
}

bool tree_sitter_canoa_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid) {
  Scanner *scanner = payload;
  char word[12];
  switch (scanner->phase) {
    case OPEN_FENCE:
      if (!valid[RAW_FENCE]) return false;
      skip_blanks(lexer, true);
      for (scanner->fence = 0; lexer->lookahead == '`'; ++scanner->fence) lexer->advance(lexer, false);
      return scanner->fence && accept(scanner, lexer, RAW_FENCE, CONTENT);
    case CONTENT:
      if (!valid[RAW_CONTENT]) return false;
      for (bool any = false;; any = true) {
        lexer->mark_end(lexer);
        if (lexer->eof(lexer)) return any && accept(scanner, lexer, RAW_CONTENT, NONE);
        uint32_t run = 0;
        for (; lexer->lookahead == '`'; ++run) lexer->advance(lexer, false);
        if (run == scanner->fence) return accept(scanner, lexer, RAW_CONTENT, CLOSE_FENCE);
        if (!run) lexer->advance(lexer, false);
      }
    case CLOSE_FENCE:
      if (!valid[RAW_FENCE]) return false;
      while (lexer->lookahead == '`') lexer->advance(lexer, false);
      return accept(scanner, lexer, RAW_FENCE, NONE);
    case TAG:
      if (!valid[ATTRIBUTE_TAG]) return false;
      read_word(lexer, word);
      return accept(scanner, lexer, ATTRIBUTE_TAG, PAREN);
    case PAREN:
      if (!valid[ATTRIBUTE_OPEN] || lexer->lookahead != '(') return false;
      lexer->advance(lexer, false);
      return accept(scanner, lexer, ATTRIBUTE_OPEN, lexer->lookahead == ')' ? NONE : TEXT);
    case TEXT: {
      if (!valid[ATTRIBUTE_CONTENT]) return false;
      // With no matching `)`, the text ends with its first line.
      bool line = false;
      for (uint32_t depth = 0; !lexer->eof(lexer); lexer->advance(lexer, false)) {
        if (lexer->lookahead == ')' && depth-- == 0) { line = false; break; }
        if (lexer->lookahead == '(') ++depth;
        if (!line && (lexer->lookahead == '\n' || lexer->lookahead == '\r')) { line = true; lexer->mark_end(lexer); }
      }
      if (!line) lexer->mark_end(lexer);
      return accept(scanner, lexer, ATTRIBUTE_CONTENT, NONE);
    }
    default: break;
  }
  if (valid[STRING_END] && !valid[RAW_TAG])
    return (lexer->eof(lexer) || lexer->lookahead == '\n' || lexer->lookahead == '\r') && accept(scanner, lexer, STRING_END, NONE);
  if (!valid[RAW_TAG] && !valid[ATTRIBUTE_AT] && !valid[TYPE_WORD] && !valid[TEST_WORD]) return false;
  while (lexer->lookahead == ' ' || lexer->lookahead == '\t' || lexer->lookahead == '\r' || lexer->lookahead == '\n')
    lexer->advance(lexer, true);
  if (lexer->lookahead == '@' && valid[ATTRIBUTE_AT]) {
    lexer->advance(lexer, false);
    lexer->mark_end(lexer);
    read_word(lexer, word);
    return one_of(word, TARGETS) && lexer->lookahead == '(' && accept(scanner, lexer, ATTRIBUTE_AT, TAG);
  }
  read_word(lexer, word);
  if (!word[0]) return false;
  lexer->mark_end(lexer);
  if (valid[RAW_TAG] && one_of(word, TARGETS)) {
    skip_blanks(lexer, false);
    return lexer->lookahead == '`' && accept(scanner, lexer, RAW_TAG, OPEN_FENCE);
  }
  if (valid[TYPE_WORD] && !strcmp(word, "type")) {
    skip_blanks(lexer, false);
    if (!is_word(lexer->lookahead) || (lexer->lookahead >= '0' && lexer->lookahead <= '9')) return false;
    read_word(lexer, word);
    return !one_of(word, AFTER_NAME) && accept(scanner, lexer, TYPE_WORD, NONE);
  }
  if (valid[TEST_WORD] && !strcmp(word, "test")) {
    skip_blanks(lexer, false);
    return lexer->lookahead == '"' && accept(scanner, lexer, TEST_WORD, NONE);
  }
  return false;
}
