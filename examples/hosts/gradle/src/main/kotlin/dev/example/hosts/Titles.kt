package dev.example.hosts

import dev.example.hosts.shared.todo.Todo
import dev.example.hosts.shared.todo.open

/** The titles of the open todos. `open` and `Todo` are Canoa code of the package `shared`. */
fun openTitles(todos: List<Todo>): List<String> = open(todos).map { it.title }
