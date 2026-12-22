#!/bin/sh
# The `tsc` 7.0 of the scenes in `engine.rs`. A check finds no error. With `--api` it gives recorded answers, and the
# file `engine` of the project names the failure at the first call of a question.
[ "$1" = --api ] || exit 0
: > started
id=0
frame() {
  printf 'Content-Length: %s\r\n\r\n%s' "${#1}" "$1"
}
reply() {
  frame "{\"jsonrpc\":\"2.0\",\"id\":$id,$1}"
}
while IFS= read -r header; do
  IFS= read -r _
  call=$(dd bs=1 count="$(printf %s "$header" | tr -dc 0-9)" 2>/dev/null)
  id=$((id + 1))
  case $call in
    *'"method":"initialize"'*) reply '"result":{"currentDirectory":"/"}' ;;
    *'"method":"updateSnapshot"'*) reply "\"result\":{\"snapshot\":$id,\"projects\":[{\"id\":\"p\"}]}" ;;
    *'"method":"release"'*) reply '"result":true' ;;
    *'"method":"getSymbolAtPosition"'*)
      case $(cat engine) in
        error) reply '"error":{"code":-32603,"message":"no answer"}'; continue ;;
        bytes) echo 'not a header'; continue ;;
        json) frame '{}'; continue ;;
        id) id=99 ;;
        end) exit 1 ;;
        wait) while [ ! -e go ]; do sleep 0.01; done ;;
      esac
      reply '"result":{"id":1,"name":"node","flags":2}'
      ;;
    *'"method":"getTypeAtPosition"'*) reply '"result":{"id":2,"flags":1048576}' ;;
    *'"method":"typeToString"'*) reply '"result":"Node"' ;;
    *'"method":"getDocumentationComment"'*) reply '"result":"A node."' ;;
  esac
done
