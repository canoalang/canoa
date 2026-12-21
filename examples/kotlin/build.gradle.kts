import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    kotlin("jvm") version "2.4.10"
    id("com.android.application") version "9.5.1" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.10" apply false
    application
}

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    testImplementation(kotlin("test"))
}
application { mainClass = "dev.example.kotlin.MainKt" }
tasks.test { useJUnitPlatform() }

// Canoa (PRJ2): runs the compiler before Kotlin compiles. Written by `canoa new`; the code is yours.
abstract class CanoaCompile @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Input abstract val tool: Property<String>
    @get:Input abstract val mode: Property<String>
    @get:Internal abstract val packageDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    init { outputs.upToDateWhen { false } }   // canoa knows its inputs; it rewrites only changed files

    @TaskAction fun compile() {
        val run = runCatching {
            exec.exec {
                workingDir = packageDir.get().asFile
                commandLine(tool.get(), "build", "--target", "kotlin", mode.get(), "--out-dir", outputDir.get().asFile.absolutePath)
                isIgnoreExitValue = true
            }
        }.getOrElse { e ->
            val error = generateSequence(e) { it.cause }.last().message
            throw GradleException("canoa was not found ($error). Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.")
        }
        if (run.exitValue != 0) throw GradleException("canoa build failed. The errors are above.")
    }
}

/** How a hook finds the compiler (PRJ5): CANOA_BINARY, then node_modules/canoa upwards, then PATH. */
fun canoaBinary(): String {
    System.getenv("CANOA_BINARY")?.takeIf { it.isNotEmpty() }?.let { return it }
    val system = System.getProperty("os.name").lowercase()
    val os = when { system.startsWith("mac") -> "darwin"; system.startsWith("windows") -> "win32"; else -> "linux" }
    val arch = if (System.getProperty("os.arch") in setOf("aarch64", "arm64")) "arm64" else "x64"
    val exe = if (os == "win32") "canoa.exe" else "canoa"
    var dir: File? = layout.projectDirectory.asFile
    while (dir != null) {
        val link = File(dir, "node_modules/canoa")
        if (link.exists()) {
            val bin = File(link.canonicalFile.parentFile, "@canoa/cli-$os-$arch/$exe")
            check(bin.isFile) { "${link.canonicalPath} has no package @canoa/cli-$os-$arch. Run `npm install`." }
            return bin.path
        }
        dir = dir.parentFile
    }
    return exe
}

val canoaCompile = tasks.register<CanoaCompile>("canoaCompile") {
    tool = canoaBinary()
    mode = if (providers.gradleProperty("canoaRelease").orNull == "true") "--release" else "--debug"
    packageDir = layout.projectDirectory
    outputDir = layout.buildDirectory.dir("generated/canoa/kotlin")
}
kotlin.sourceSets.named("main") { kotlin.srcDir(canoaCompile.flatMap { it.outputDir }) }
