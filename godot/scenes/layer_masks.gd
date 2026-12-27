extends Node

@onready var main = get_parent()
@onready var canvas = main.get_node("%PaintCanvas")
@onready var picker = main.get_node("%LabPicker")
@onready var layer_menu = main.get_node("%LayerMenu")
var menu = PopupMenu.new()
var add
var controls
var editing = false
var mask_color = Color.BLACK
var mini = false

func _ready():
    var body = main.get_node("%LayerScroll").get_parent()
    var bar = HBoxContainer.new()
    bar.name = "MaskBar"
    body.add_child(bar)
    add = action(bar,"+ Mask","Add a mask from the selection or reveal everything. Alt-click to invert.",add_mask)
    add.name = "AddMask"
    add.size_flags_horizontal = Control.SIZE_EXPAND_FILL
    controls = HBoxContainer.new()
    controls.visible = false
    bar.add_child(controls)
    action(controls,"Hide","Paint black · X swaps black and white",set_color.bind(Color.BLACK))
    action(controls,"Show","Paint white · X swaps black and white",set_color.bind(Color.WHITE))
    action(controls,"Done","Edit artwork again",finish)
    add_child(menu)
    menu.id_pressed.connect(command)
    install_menu.call_deferred()

func action(parent,title,tip,callback):
    var b = Button.new()
    b.text = title
    b.tooltip_text = tip
    b.focus_mode = Control.FOCUS_NONE
    b.pressed.connect(callback)
    parent.add_child(b)
    return b

func install_menu():
    layer_menu.add_separator()
    layer_menu.add_item("Add layer mask",100)
    layer_menu.add_item("Mask from selection",101)
    layer_menu.add_item("Mask from layer below",102)
    layer_menu.add_check_item("Paint layer mask",110)
    layer_menu.add_item("Remove mask",103)
    layer_menu.about_to_popup.connect(func():
        var has_mask = canvas.document.layer_mask_flags()!=0
        layer_menu.set_item_disabled(layer_menu.get_item_index(100),has_mask)
        layer_menu.set_item_disabled(layer_menu.get_item_index(101),canvas.selection_alpha().is_empty())
        layer_menu.set_item_disabled(layer_menu.get_item_index(102),canvas.document.selected_layer()==0)
        layer_menu.set_item_disabled(layer_menu.get_item_index(103),not has_mask)
        layer_menu.set_item_checked(layer_menu.get_item_index(110),canvas.mask_mode()!=0))
    layer_menu.id_pressed.connect(layer_action)

func layer_action(id):
    match id:
        100,101: create_mask(false)
        102:
            canvas.finish_interaction()
            canvas.document.mask_below()
            if canvas.document.layer_mask_flags(): target(false)
        103: command(5)
        110:
            if canvas.mask_mode(): finish()
            elif canvas.document.layer_mask_flags(): target(false)
            else: create_mask(false)

func _process(_delta):
    var active = canvas.mask_mode()!=0
    var compact = not main.get_node("%AddLayer").visible
    if active!=editing:
        editing = active
        if active:
            canvas.set_meta("artwork_color",picker.get_selected_color())
            set_color(mask_color)
        else:
            if not canvas.has_meta("artwork_color"):
                controls.visible = false
                return
            mask_color = picker.get_selected_color()
            picker.set_rgb_color(canvas.get_meta("artwork_color"))
            canvas.remove_meta("artwork_color")
    if mini!=compact or controls.visible!=active:
        mini = compact
        controls.visible = active
        controls.get_child(0).visible = not compact
        controls.get_child(1).visible = not compact
    var flags = canvas.document.layer_mask_flags()
    var masked = flags!=0
    var title = "Mask ▾" if masked else "+ Mask"
    if not compact and masked:
        if canvas.mask_mode()==2: title = "Mask view ▾"
        elif flags&2: title = "Mask off ▾"
        elif not active: title = "Layer mask ▾"
    if title!=add.text:
        add.text = title
        add.tooltip_text = "Layer mask options" if masked else "Add mask from selection or reveal all · Alt-click to invert"

func set_color(color):
    picker.set_rgb_color(color)

func swap_color():
    set_color(Color.WHITE if picker.get_selected_color().get_luminance()<0.5 else Color.BLACK)

func add_mask():
    if canvas.document.layer_mask_flags():
        popup(add.get_screen_position())
    else:
        create_mask(Input.is_key_pressed(KEY_ALT))

func create_mask(invert):
    canvas.create_layer_mask(invert)
    target(false)

func target(solo):
    canvas.edit_mask(true,solo)
    if canvas.tool==2 or canvas.tool in range(8,17) or canvas.has_meta("art_active"):
        main.select_tool(0)
    main.refresh()

func finish():
    canvas.edit_mask(false,false)
    main.refresh()

func add_thumbnail(row,index,flags,bytes,active,small):
    if not small:
        var link = action(row,"","Unlink mask to transform it independently" if not flags&4 else "Link mask to artwork",link_mask.bind(index))
        link.name = "MaskLink"
        link.flat = true
        link.custom_minimum_size.x = 16
        link.draw.connect(draw_link.bind(link,not flags&4))
    var thumb = Button.new()
    thumb.name = "MaskThumbnail"
    thumb.focus_mode = Control.FOCUS_NONE
    thumb.flat = true
    thumb.custom_minimum_size = Vector2.ONE*(24 if small else 36)
    thumb.size_flags_vertical = Control.SIZE_SHRINK_CENTER
    thumb.tooltip_text = "Edit mask · Ctrl-click to select at 50% coverage · Shift-click to enable or disable · Alt-click to view mask · Right-click for options"
    var tex = ImageTexture.create_from_image(Image.create_from_data(32,32,false,Image.FORMAT_L8,bytes))
    thumb.draw.connect(draw_mask.bind(thumb,tex,active,flags&2))
    thumb.gui_input.connect(thumbnail_input.bind(index))
    row.add_child(thumb)

func draw_link(b,linked):
    var p = b.size/2
    var color = Color.WHITE if linked else Color.GRAY
    for y in [-3,3]:
        b.draw_arc(p+Vector2(0,y if linked else y*1.7),3.7,0,TAU,24,color,1.4,true)
    if not linked: b.draw_line(p+Vector2(-6,3),p+Vector2(6,-3),color,1.5,true)

func draw_mask(b,tex,active,disabled):
    var rect = Rect2(Vector2.ZERO,b.size)
    b.draw_texture_rect(tex,rect.grow(-3),false)
    b.draw_rect(rect.grow(-1),Color("55d8ff") if active else Color("808080"),false,2 if active else 1)
    if disabled:
        b.draw_line(Vector2(3,3),b.size-Vector2(3,3),Color.TOMATO,3,true)
        b.draw_line(Vector2(3,b.size.y-3),Vector2(b.size.x-3,3),Color.TOMATO,3,true)

func select_row(index):
    canvas.finish_interaction()
    if canvas.document.selected_layer()!=index:
        canvas.edit_mask(false,false)
    canvas.document.choose_many(index,0)
    canvas.reload_document()

func link_mask(index):
    select_row(index)
    command(3)

func thumbnail_input(event,index):
    if not event is InputEventMouseButton or not event.pressed: return
    if event.button_index not in [MOUSE_BUTTON_LEFT,MOUSE_BUTTON_RIGHT]: return
    select_row(index)
    if event.button_index==MOUSE_BUTTON_RIGHT:
        popup(main.get_screen_position()+main.get_local_mouse_position())
        main.refresh()
    elif event.ctrl_pressed:
        canvas.select_layer_mask()
        main.refresh()
    elif event.shift_pressed:
        command(2)
    else:
        target(event.alt_pressed and canvas.mask_mode()!=2)

func popup(pos):
    var flags = canvas.document.layer_mask_flags()
    menu.clear()
    menu.add_item("Edit mask",0)
    menu.add_item("Show composite" if canvas.mask_mode()==2 else "View mask alone    Alt-click",1)
    menu.add_item("Enable mask" if flags&2 else "Disable mask    Shift-click",2)
    menu.add_item("Link mask" if flags&4 else "Unlink mask",3)
    menu.add_item("Invert mask",4)
    menu.add_item("Load selection    Ctrl-click",7)
    menu.add_separator()
    menu.add_item("Apply mask",6)
    menu.set_item_disabled(menu.get_item_index(6),not flags&8)
    menu.set_item_tooltip(menu.get_item_index(6),"Bake into raster pixels on all frames. Rasterize live artwork first.")
    menu.add_item("Delete mask",5)
    menu.reset_size()
    menu.position = Vector2i(pos)
    menu.popup()

func command(id):
    canvas.finish_interaction()
    match id:
        0: target(false)
        7: canvas.select_layer_mask()
        1: target(canvas.mask_mode()!=2)
        2,3,4,5,6:
            if id==5: canvas.document.set_mask(PackedByteArray())
            else: canvas.document.mask_command({2:"disable",3:"link",4:"invert",6:"apply"}[id])
            canvas.reload_document()
            main.refresh()
