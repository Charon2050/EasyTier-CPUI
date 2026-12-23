import groovy.json.JsonSlurper
import java.util.Properties

plugins {
    id("com.android.application")
}

val workspace = rootDir.resolve("../..")
val rustPackage = "easytier-gui"
val abis = providers.gradleProperty("cpui.abis")
    .orElse("arm64-v8a")
    .get()
    .split(',')
    .map(String::trim)
    .filter(String::isNotEmpty)
val minimumSdk = 26

// Locate CPUI's Java sources (`dev.cpui.CpuiActivity` & IME views) from Cargo metadata.
val cpuiJava = providers.exec {
    workingDir = workspace
    commandLine("cargo", "metadata", "--format-version", "1")
}.standardOutput.asText.get().let { metadata ->
    @Suppress("UNCHECKED_CAST")
    val packages = (JsonSlurper().parseText(metadata) as Map<String, Any>)["packages"] as List<Map<String, Any>>
    val manifest = packages.first { it["name"] == "cpui" }["manifest_path"] as String
    File(manifest).resolveSibling("android/java")
}

val rustLibraries = layout.buildDirectory.dir("rust").get().asFile

val keystore = rootDir.resolve("keystore.properties").takeIf(File::exists)?.let { file ->
    Properties().apply { file.inputStream().use { load(it) } }
}

android {
    namespace = "com.kkrainbow.easytier"
    compileSdk = 35
    ndkVersion = providers.gradleProperty("cpui.ndkVersion").orElse("27.2.12479018").get()

    defaultConfig {
        applicationId = "com.kkrainbow.easytier"
        minSdk = minimumSdk
        targetSdk = 35
        versionCode = 20702
        versionName = "2.7.2"
        ndk {
            abiFilters += abis
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            java.srcDir(cpuiJava)
            jniLibs.srcDir(rustLibraries)
        }
    }

    signingConfigs {
        keystore?.let { properties ->
            create("release") {
                val storePath = properties.getProperty("storeFile")
                if (storePath != null) {
                    val candidate = rootDir.resolve(storePath)
                    storeFile = if (candidate.exists()) candidate else rootDir.resolve("app").resolve(storePath)
                }
                storePassword = properties.getProperty("storePassword")
                keyAlias = properties.getProperty("keyAlias")
                keyPassword = properties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
}

val cargoBuild = tasks.register<Exec>("cargoBuild") {
    workingDir = workspace
    val ndkDir = androidComponents.sdkComponents.ndkDirectory.orNull?.asFile?.path
        ?: System.getenv("ANDROID_NDK_HOME")
        ?: System.getenv("NDK_HOME")
        ?: ""
    if (ndkDir.isNotEmpty()) {
        environment("ANDROID_NDK_HOME", ndkDir)
    }
    commandLine(
        listOf("cargo", "ndk") +
            abis.flatMap { listOf("--target", it) } +
            listOf("--platform", minimumSdk.toString(), "--output-dir", rustLibraries.path) +
            listOf("build", "--release", "--lib", "--package", rustPackage),
    )
    outputs.upToDateWhen { false }
}

tasks.named("preBuild") {
    dependsOn(cargoBuild)
}
