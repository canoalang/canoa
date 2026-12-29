package dev.example.duration

import java.nio.file.Files
import java.nio.file.Path

fun changedAt(path: String): Long = Files.getLastModifiedTime(Path.of(path)).toMillis()
