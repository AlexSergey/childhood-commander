# Viewing 3D models: 3DS with its textures

**Since:** 2026-12-06

## Problem

F3 on a `.3ds` model should show it in 3D, with the textures that lie next to it applied (the user, 2026-12-06).
This is one kind of file the [viewer](./viewer.md) handles.

## Direction

- **A 3D view** in the web view (WebGL): rotate around the model, zoom, pan, reset the camera, fit the model to the
  window. Toggles: textures on and off, wireframe, the lights; the model's size, its objects and its polygon count.
- **Textures are found beside the model**: the names the file asks for, looked up in the model's folder and its
  usual subfolders (`textures/`, `maps/`), ignoring case, since old 3DS files store short upper-case names
  (`WOOD01.JPG` for `wood01.jpg`). A texture that is not found is listed, and its surfaces get a plain placeholder.
- **Texture formats**: what WebKit decodes (JPEG, PNG, GIF, BMP); TGA, DDS and the like are decoded by the core.
- **Read-only, inside the folder**: the viewer reads only the model and the textures of its folder through its
  read-only channel; a texture path that leads out of the folder is not followed.
- **Other formats on the same view**: OBJ with its MTL and textures, glTF/GLB, STL, PLY; the surveyed preview library
  (see [viewer](./viewer.md)) covers several of them, but 3DS was not on its list.
- Open: a render library under a permissive licence versus our own loader for 3DS (the chunk format is simple and
  documented); materials beyond a diffuse texture (bump, opacity, reflection); animated models; huge models.
