// A light's shadows: the project's at first (null), its own once chosen,
// copied with it, and the project's again with null (decision 100).
class Main {
    static func main() {
        const sun = Light("Sun", "directional")
        Debug.print(Main.shown(sun))

        sun.shadow_resolution = 4096
        sun.shadows = true
        Debug.print(Main.shown(sun))

        const twin = sun.copy()
        twin.shadow_resolution = 512
        Debug.print(Main.shown(twin) + " / " + Main.shown(sun))

        twin.shadows = null
        Debug.print(Main.shown(twin))
        twin.shadow_resolution = null
        Debug.print(Main.shown(twin))

        const lamp = Light("Lamp", "point")
        lamp.shadows = !(lamp.shadows ?? true)
        Debug.print(Main.shown(lamp))
        Debug.print((lamp.shadow_resolution == null).to_string())
    }

    static func shown(light: Light) -> string {
        const casts = light.shadows?.to_string() ?? "project"
        const resolution = light.shadow_resolution?.to_string() ?? "project"
        return casts + " " + resolution
    }
}
