extends Node

# NuPaint packs contain data only. Never load scripts or libraries from these folders.
const CONFIG="user://packs.cfg"
const CATEGORIES=["brushes","particles","shaders"]
const LIMIT=128
var roots=[]
var catalog={}
var active={}
var errors=[]
var config=ConfigFile.new()
var manager=MenuButton.new()
var status=AcceptDialog.new()
var safe=false
@onready var main=get_parent()
@onready var canvas=main.get_node("%PaintCanvas")

func _ready():
    safe="--no-mods" in OS.get_cmdline_user_args()
    var root=ProjectSettings.globalize_path("res://").trim_suffix("/").get_base_dir() if OS.has_feature("editor") else OS.get_executable_path().get_base_dir()
    if OS.get_name()=="macOS" and not OS.has_feature("editor"):
        root=root.get_base_dir().get_base_dir().get_base_dir()
    roots=[root.path_join("mods"),ProjectSettings.globalize_path("user://mods")]
    DirAccess.make_dir_recursive_absolute(roots[1])
    config.load(CONFIG)
    manager.text="Mods ▾"
    manager.flat=false
    manager.add_theme_font_size_override("font_size",13)
    main.get_node("ProjectBar").add_child(manager)
    manager.get_popup().id_pressed.connect(_choice)
    status.title="NuPaint · Mod packs"
    add_child(status)
    await get_tree().process_frame
    reload_mods()

func _valid_name(value):
    return value is String and value.length() in range(1,41) and value==value.strip_edges() and not "\n" in value and not "\r" in value

func _read_pack(file):
    var f=FileAccess.open(file,FileAccess.READ)
    if not f or f.get_length()>262144:return "Cannot read manifest or it exceeds 256 KiB"
    var parser=JSON.new()
    if parser.parse(f.get_as_text())!=OK:return "Line %d — %s"%[parser.get_error_line(),parser.get_error_message()]
    var pack=parser.data
    if not pack is Dictionary or pack.get("api")!=2:return "Expected a NuPaint API 2 manifest"
    if not pack.get("id") is String or not pack.id.is_valid_ascii_identifier() or pack.id.length()>64 or not _valid_name(pack.get("name")):
        return "Invalid pack id or display name"
    if catalog.has(pack.id):return "Duplicate id "+pack.id
    var count=0
    for kind in CATEGORIES:
        var items=pack.get(kind,[])
        if not items is Array:return kind+" must be an array"
        var names=[]
        for item in items:
            if not item is Dictionary or not _valid_name(item.get("name")) or item.name in names:return "Missing or duplicate name in "+kind
            names.append(item.name)
            count+=1
            if count>64:return "Limit of 64 items per pack"
            if kind=="particles" and not main.get_node("Generators").valid_defaults(item.get("defaults",{})):
                return "Invalid particle defaults in "+item.name
            if not PaintDocument.validate_pack_item(kind,JSON.stringify(item)):
                return "Invalid formula or settings in "+kind+" / "+item.name
    if count==0:return "No brushes, particles or shaders"
    pack.path=file
    catalog[pack.id]=pack
    return ""

func reload_mods():
    errors.clear()
    catalog.clear()
    active.clear()
    for root in roots:
        if not DirAccess.dir_exists_absolute(root):continue
        for folder in DirAccess.get_directories_at(root):
            var file=root.path_join(folder).path_join("mod.json")
            if not FileAccess.file_exists(file):continue
            var error=_read_pack(file)
            if error:errors.append(file+" — "+error)
    var tips=main.find_child("BrushTips",true,false)
    var base_count=canvas.reset_pack_tips()
    if tips.selected>=base_count:tips.select(0)
    while tips.item_count>base_count:tips.remove_item(tips.item_count-1)
    var shaders=PackedStringArray()
    var particles=[]
    for id in catalog:
        var pack=catalog[id]
        if safe or not config.get_value("enabled",id,false):continue
        if tips.item_count+pack.get("brushes",[]).size()>LIMIT or particles.size()+pack.get("particles",[]).size()>LIMIT or shaders.size()+pack.get("shaders",[]).size()>LIMIT:
            errors.append(pack.name+" — too many enabled items")
            continue
        for brush in pack.get("brushes",[]):
            var pixels=canvas.add_pack_tip(JSON.stringify(brush))
            var icon=ImageTexture.create_from_image(Image.create_from_data(84,24,false,Image.FORMAT_RGBA8,pixels))
            tips.add_icon_item(icon,brush.name)
            tips.set_item_tooltip(tips.item_count-1,pack.name)
        for shader in pack.get("shaders",[]):shaders.append(JSON.stringify(shader))
        particles.append_array(pack.get("particles",[]))
        active[id]=pack
    main.get_node("%Shaders").set_pack_shaders(shaders)
    main.get_node("Generators").pack_particles=particles
    _menu()

func enable(id,on):
    if safe or not catalog.has(id):return
    config.set_value("enabled",id,on)
    var result=config.save(CONFIG)
    reload_mods()
    if result!=OK:_show_status("Could not save enabled packs.")

func _menu():
    var menu=manager.get_popup()
    menu.clear()
    menu.add_item("Open Mods Folder",1)
    menu.add_item("Reload Packs",2)
    menu.add_item("Pack Details · %d errors"%errors.size(),3)
    if DirAccess.dir_exists_absolute(roots[0]):menu.add_item("Open Bundled Packs",4)
    menu.add_separator("Safe mode" if safe else "Installed packs")
    for id in catalog:
        var pack=catalog[id]
        menu.add_check_item(pack.name,10+catalog.keys().find(id))
        menu.set_item_checked(-1,active.has(id))
        menu.set_item_disabled(-1,safe)
        menu.set_item_tooltip(-1,pack.path)

func _choice(index):
    match index:
        1:OS.shell_open(roots[1])
        2:reload_mods()
        3:
            var lines=["Place a folder containing mod.json in Mods, then reload and enable the pack.",""]
            for id in catalog:
                var pack=catalog[id]
                lines.append(pack.name+("  ·  Enabled" if active.has(id) else "  ·  Disabled"))
                for kind in CATEGORIES:
                    var names=pack.get(kind,[]).map(func(item):return item.name)
                    if names:lines.append("  "+kind.capitalize()+" — "+", ".join(names))
            _show_status("\n".join(lines+[""]+errors))
        4:OS.shell_open(roots[0])
        _:
            if index<10 or index-10>=catalog.size():return
            var id=catalog.keys()[index-10]
            enable(id,config.get_value("enabled",id,false)==false)

func edit_layer():
    _show_status("This legacy layer retains its pixels. Rasterize it to paint on it.")

func _show_status(text):
    var report=status.get_node_or_null("Report")
    if not report:
        report=RichTextLabel.new()
        report.name="Report"
        report.selection_enabled=true
        status.add_child(report)
    var available=get_tree().root.size-Vector2i(48,136)
    report.custom_minimum_size=Vector2(clampi(available.x,120,560),clampi(available.y,60,320))
    report.text=text
    report.scroll_to_line(0)
    status.reset_size()
    status.popup_centered()
