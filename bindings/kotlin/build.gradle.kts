plugins {
    kotlin("jvm") version "2.1.0"
}

group = "za.money"
version = "0.1.0"

repositories {
    mavenCentral()
}

dependencies {
    implementation("net.java.dev.jna:jna:5.15.0")
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
    val ffiDir = rootProject.projectDir.resolve("../../target/release").canonicalPath
    systemProperty("jna.library.path", ffiDir)
}

kotlin {
    jvmToolchain(21)
}
