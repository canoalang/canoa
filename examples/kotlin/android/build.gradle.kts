import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "dev.example.kotlin.android"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.example.kotlin.android"
        minSdk = 34
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }
    buildFeatures { compose = true }
    buildTypes {
        release {
            // R8, the release flag of TGT6.
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
}

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.compose.material3:material3:1.4.0")
}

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

androidComponents {
    onVariants { variant ->
        val task = tasks.register<CanoaCompile>("canoaCompile${variant.name.replaceFirstChar { it.uppercase() }}") {
            tool = canoaBinary()
            mode = if (variant.buildType == "release") "--release" else "--debug"
            packageDir = layout.projectDirectory
        }
        variant.sources.kotlin?.addGeneratedSourceDirectory(task, CanoaCompile::outputDir)
    }
}
