use bevy::prelude::*;
use bevy_ecs_tiled::prelude::*;
use bevy::window::*;
use bevy::time::Timer;
use rand::Rng;
fn main() {
    App::new()
        .insert_resource(MouseWorldPosition(Vec2::ZERO))
        .insert_resource(ClearColor(Color::srgb(0.3843, 0.6431, 0.4666)))
        .add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()))
        .insert_state::<GameState>(GameState::Playing)
        .add_plugins(TiledPlugin::default())
        .insert_resource(Facing::Right)
        .insert_resource(WaveCount(1))
        .insert_resource(Score(0))
        .add_systems(Update, check_and_respawn_enemies.run_if(in_state(GameState::Playing)))
        .add_systems(Startup,change_window_mode)
        .add_systems(Startup,play_background_audio)
        .add_systems(Startup,spawn_map)
        .add_systems(Startup,setup)
        .add_systems(Startup,knife)
        .add_systems(Startup, camera.in_set(StartupSystem::Camera))
        .add_systems(Startup, text.in_set(StartupSystem::Text).after(StartupSystem::Camera))
        .add_systems(Startup,spawn_slash)
        .add_systems(Update, toggle_pause)
        .add_systems(Update, player_enemy_collision_system.run_if(in_state(GameState::Playing)))
        .add_systems(Update, (slash_enemy_collision_system,death_effect_system,))
        .add_systems(Update, slash_visibility_delay_system)
        .add_systems(Update,slash.run_if(in_state(GameState::Playing)))
        .add_systems(Update,slash_lifetime_system)
        .add_systems(Update,sync_physical_to_transform)
        .add_systems(Update,sync_knife_physical_to_transform)
        .add_systems(Update, knife_point_to_cursor)
        .add_systems(Update, slash_point_to_cursor)
        .add_systems(Update, mouse)
        .add_systems(Update, update_camera)
        .add_systems(Update, reset_is_moving)
        .add_systems(Update, enemy_movement.run_if(in_state(GameState::Playing)))
        .add_systems(Update, score_update_system)
        .add_systems(FixedUpdate,(handle_input,advance_physics).run_if(in_state(GameState::Playing)))
        .add_systems(Update, animate_sprite_if_moving)
        .add_systems(RunFixedMainLoop,interpolate_rendered_transform.in_set(RunFixedMainLoopSystem::AfterFixedMainLoop))
        .run();
}

#[derive(Debug, Component, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
struct AccumulatedInput(Vec2);

#[derive(Debug, Component, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
struct Velocity(Vec3);

#[derive(Debug, Component, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
struct PhysicalTranslation(Vec3);

#[derive(Debug, Component, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
struct PreviousPhysicalTranslation(Vec3);

#[derive(Component)]
struct Player;

#[derive(Component)]
struct Knife;

#[derive(Component)]
struct Slash;

#[derive(Component)]
struct Enemy;

#[derive(Component,Copy, Clone)]
struct AnimationIndices {
    first: usize,
    last: usize,
}

#[derive(Component, Deref, DerefMut)]
struct AnimationTimer(Timer);

#[derive(Component)]
struct IsMoving(pub bool);

#[derive(Resource, Default)]
struct MouseWorldPosition(pub Vec2);

#[derive(Component)]
struct SlashLifetime(Timer);

#[derive(Resource, PartialEq, Eq, Copy, Clone, Debug)]
enum Facing {
    Left,
    Right,
}

#[derive(Component)]
struct VisibilityDelay(Timer);

#[derive(Component)]
struct DeathEffect;

#[derive(Component)]
struct DeathEffectTimer(Timer);

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, States, Default)]
enum GameState {
    #[default]
    Playing,
    Paused,
}

#[derive(Resource)]
struct WaveCount(u32);

#[derive(Component)]
struct MainCamera;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum StartupSystem {
    Camera,
    Text,
}

#[derive(Resource, Default)]
struct Score(pub u32);

#[derive(Component)]
struct ScoreText;

fn player_enemy_collision_system(
    mut score: ResMut<Score>,
    player_query: Query<&Transform, With<Player>>,
    enemy_query: Query<&Transform, With<Enemy>>,
) {
    const PLAYER_SIZE: Vec2 = Vec2::splat(15.0); 
    const ENEMY_SIZE: Vec2 = Vec2::splat(36.0);  

    if let Ok(player_transform) = player_query.single() {
        let player_pos = player_transform.translation.truncate();

        for enemy_transform in enemy_query.iter() {
            let enemy_pos = enemy_transform.translation.truncate();

            let collision = player_pos.x < enemy_pos.x + ENEMY_SIZE.x
                && player_pos.x + PLAYER_SIZE.x > enemy_pos.x
                && player_pos.y < enemy_pos.y + ENEMY_SIZE.y
                && player_pos.y + PLAYER_SIZE.y > enemy_pos.y;

            if collision {
                score.0 = 0;

                break;
            }
        }
    }
}

fn text(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    camera_query: Query<Entity, With<MainCamera>>,
) {
    if let Ok(camera_entity) = camera_query.single() {
        let font: Handle<Font> = asset_server.load("fonts/DepartureMono-Regular.ttf");
        let text_font = TextFont {
            font: font.clone(),
            font_size: 50.0,
            ..default()
        };

        commands.entity(camera_entity).with_children(|parent| {
            parent
                .spawn((
                    Text2d::new("Score:"),
                    text_font.clone(),
                    TextLayout::new_with_justify(JustifyText::Center),
                    Transform::from_translation(Vec3::new(-750.0, 450.0, 100.0)),
                ))
                .with_children(|score_parent| {
                    score_parent.spawn((
                        TextSpan::from("0"), 
                        TextFont {
                            font,
                            font_size: 50.0,
                            ..default()
                        },
                        ScoreText, 
                    ));
                });
        });
    } else {
        warn!("MainCamera entity not found. Text was not spawned.");
    }
}


fn check_and_respawn_enemies(
    commands: Commands,
    enemy_query: Query<Entity, With<Enemy>>,
    asset_server: Res<AssetServer>,
    texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut wave: ResMut<WaveCount>,
    game_state: Res<State<GameState>>,
) {
    if *game_state.get() != GameState::Playing {
        return;
    }

    if enemy_query.is_empty() {
        wave.0 += 1;
        enemy(
            commands,
            asset_server,
            texture_atlas_layouts,
            wave,
        );
    }
}

fn toggle_pause(
    mut next_state: ResMut<NextState<GameState>>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    current_state: Res<State<GameState>>,
) {
    if keyboard_input.just_pressed(KeyCode::Enter) {
        match current_state.get() {
            GameState::Playing => next_state.set(GameState::Paused),
            GameState::Paused => next_state.set(GameState::Playing),
        }
    }
}

pub const NUMBER_OF_ENEMIES: usize = 4;

fn change_window_mode(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    for mut window in windows.iter_mut() {
        window.mode =
            WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current);
    }
}

fn mouse(
    q_window: Query<&Window>,
    q_camera: Query<(&Camera, &GlobalTransform)>,
    mut mouse_pos: ResMut<MouseWorldPosition>,
) {
    let (camera, camera_transform) = q_camera.single().unwrap();
    let window = q_window.single().unwrap();

    if let Some(world_pos) = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor).ok())
        .map(|ray| ray.origin.truncate())
    {
        mouse_pos.0 = world_pos;
    }
}

fn play_background_audio(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
) {
    let audio = asset_server.load("maps/tilesets/LUSIADAS.mp3");
    commands.spawn((
    AudioPlayer::new(audio),
    PlaybackSettings::LOOP,
  ));
}

fn camera(mut commands: Commands) {
commands.spawn((
    Camera2d,
    Transform::from_xyz(0.0, 0.0, 0.0),
    MainCamera,
));
}


fn spawn_map(mut commands: Commands, asset_server: Res<AssetServer>) {
    let map_handle: Handle<TiledMapAsset> = asset_server.load("maps/map.tmx");
    commands.spawn((
        TiledMap(map_handle),
        Transform::from_xyz(-550.0, -550.0, -1.0).with_scale(Vec3::splat(4.0)), 
    ));
}

fn knife(mut commands: Commands, asset_server: Res<AssetServer>) {
     let texture = asset_server.load("maps/tilesets/knife.png");
     let initial_pos = Vec3::new(17.5, -12.5, 2.0);
    commands.spawn((
        Sprite::from_image(texture),
         Name::new("Knife"),
        Knife,
        IsMoving(false),
        Transform::from_xyz(17.5, -12.5, 2.0).with_scale(Vec3::splat(4.0)),
        AnimationTimer(Timer::from_seconds(0.5, TimerMode::Repeating)),
        Velocity::default(),
        AccumulatedInput::default(),
        PhysicalTranslation(initial_pos),
        PreviousPhysicalTranslation(initial_pos),
    ));
}

fn knife_point_to_cursor(
    target_pos: Option<Res<MouseWorldPosition>>,
    mut query: Query<&mut Transform, With<Knife>>,
) {
    let target_pos = if let Some(target_pos) = target_pos {
        target_pos.0
    } else {
        return;
    };

    for mut transform in &mut query {
        let knife_pos = transform.translation.truncate();
        let direction = target_pos - knife_pos;

        if direction.length_squared() > 0.0 {
            let mut angle =direction.y.atan2(direction.x);
            angle -= std::f32::consts::FRAC_PI_2;

            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
}

fn spawn_slash(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture = asset_server.load("maps/tilesets/slash.png");
    let initial_pos = Vec3::new(0.0, 0.0, 5.0);

    let mut lifetime_timer = Timer::from_seconds(0.08, TimerMode::Once);
    lifetime_timer.pause(); 

    let mut delay_timer = Timer::from_seconds(0.05, TimerMode::Once);
    delay_timer.pause(); 

    commands.spawn((
        Sprite::from_image(texture),
        Name::new("Slash"),
        Slash,
        IsMoving(false),
        Transform::from_translation(initial_pos).with_scale(Vec3::splat(4.0)),
        AnimationTimer(Timer::from_seconds(0.1, TimerMode::Repeating)),
        Velocity::default(),
        AccumulatedInput::default(),
        PhysicalTranslation(initial_pos),
        PreviousPhysicalTranslation(initial_pos),
        Visibility::Hidden, 
        SlashLifetime(lifetime_timer),
        VisibilityDelay(delay_timer),
    ));
}

fn slash_enemy_collision_system(
    mut commands: Commands,
    slash_query: Query<(&Transform, &Visibility), With<Slash>>,
    enemy_query: Query<(Entity, &Transform), With<Enemy>>,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut score: ResMut<Score>,
) {
    const SLASH_SIZE: Vec2 = Vec2::splat(32.0);
    const ENEMY_SIZE: Vec2 = Vec2::splat(36.0);

    if let Ok((slash_transform, visibility)) = slash_query.single() {
        
        if *visibility != Visibility::Visible {
            return;
        }

        let slash_pos = slash_transform.translation.truncate();

        for (enemy_entity, enemy_transform) in enemy_query.iter() {
            let enemy_pos = enemy_transform.translation.truncate();

            let collision = slash_pos.x < enemy_pos.x + ENEMY_SIZE.x
                && slash_pos.x + SLASH_SIZE.x > enemy_pos.x
                && slash_pos.y < enemy_pos.y + ENEMY_SIZE.y
                && slash_pos.y + SLASH_SIZE.y > enemy_pos.y;

            if collision {
                commands.entity(enemy_entity).despawn();

                score.0 += 1;

                let texture = asset_server.load("maps/tilesets/boom.png");
                let layout = TextureAtlasLayout::from_grid(UVec2::splat(9), 3, 1, None, None);
                let texture_atlas_layout = texture_atlas_layouts.add(layout);

                commands.spawn((
                    Sprite::from_atlas_image(
                        texture,
                        TextureAtlas {
                            layout: texture_atlas_layout,
                            index: 0,
                        },
                    ),
                    Transform::from_translation(enemy_transform.translation).with_scale(Vec3::splat(4.0)),
                    AnimationIndices { first: 0, last: 2 },
                    AnimationTimer(Timer::from_seconds(0.1, TimerMode::Repeating)),
                    DeathEffect,
                    DeathEffectTimer(Timer::from_seconds(0.3, TimerMode::Once)),
                    Name::new("DeathEffect"),
                ));
            }
        }
    }
}

fn score_update_system(score: Res<Score>, mut query: Query<&mut TextSpan, With<ScoreText>>) {
    if score.is_changed() {
        for mut span in &mut query {
            **span = score.0.to_string();
        }
    }
}

fn death_effect_system(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut AnimationTimer, &AnimationIndices, &mut Sprite, &mut DeathEffectTimer), With<DeathEffect>>,
) {
    for (entity, mut anim_timer, indices, mut sprite, mut death_timer) in query.iter_mut() {
        
        anim_timer.tick(time.delta());
        death_timer.0.tick(time.delta());

        
        if anim_timer.just_finished() {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = if atlas.index >= indices.last {
                    indices.first
                } else {
                    atlas.index + 1
                };
            }
        }

        
        if death_timer.0.finished() {
            commands.entity(entity).despawn();
        }
    }
}

fn slash_lifetime_system(
    time: Res<Time>,
    mut query: Query<(&mut SlashLifetime, &mut Visibility), With<Slash>>,
) {
    for (mut timer, mut visibility) in query.iter_mut() {
        timer.0.tick(time.delta());

        if timer.0.finished() {
            *visibility = Visibility::Hidden;
            timer.0.pause();
        }
    }
}

fn slash(
    mouser: Res<ButtonInput<MouseButton>>,
    mut slash_query: Query<(
        &mut Visibility,
        &mut SlashLifetime,
        &mut VisibilityDelay,
        &mut PhysicalTranslation,
        &mut PreviousPhysicalTranslation,
    ), With<Slash>>,
    knife_query: Query<&Transform, With<Knife>>,
) {
    if mouser.just_pressed(MouseButton::Left) {
        if let Ok(knife_transform) = knife_query.single() {
            for (
                mut visibility,
                mut lifetime_timer,
                mut delay_timer,
                mut physical_translation,
                mut previous_translation,
            ) in slash_query.iter_mut()
            {
                
                physical_translation.0 = knife_transform.translation;
                previous_translation.0 = knife_transform.translation;

                
                *visibility = Visibility::Hidden;

                
                delay_timer.0.reset();
                delay_timer.0.unpause();

                
                lifetime_timer.0.pause();
            }
        }
    }
}

fn slash_visibility_delay_system(
    time: Res<Time>,
    mut query: Query<(&mut VisibilityDelay, &mut Visibility, &mut SlashLifetime)>,
) {
    for (mut delay_timer, mut visibility, mut lifetime) in query.iter_mut() {
        if delay_timer.0.paused() {
            continue;
        }

        delay_timer.0.tick(time.delta());

        if delay_timer.0.finished() {
            *visibility = Visibility::Visible;

            lifetime.0.reset();
            lifetime.0.unpause();

            delay_timer.0.pause(); 
        }
    }
}

fn slash_point_to_cursor(
    target2_pos: Option<Res<MouseWorldPosition>>,
    mut query: Query<&mut Transform, With<Slash>>,
) {
    let mouse_pos = if let Some(mouse_pos) = target2_pos {
        mouse_pos.0
    } else {
        return;
    };

    for mut transform in &mut query {
        let slash_pos = transform.translation.truncate();
        let direction = mouse_pos - slash_pos;
        if direction.length_squared() > 0.0 {
            let mut angle = direction.y.atan2(direction.x);
            angle -= std::f32::consts::FRAC_PI_2;

            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>,mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>) {
    let texture = asset_server.load("maps/tilesets/vascog.png");
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(9), 3, 1, None, None);  
    let texture_atlas_layout = texture_atlas_layouts.add(layout);
    let animation_indices = AnimationIndices { first: 0, last: 2 };

     commands.spawn((
        Sprite::from_atlas_image(
            texture,
            TextureAtlas {
                layout: texture_atlas_layout,
                index: animation_indices.first,
            },
        ),
        Name::new("Player"),
        Player,
        IsMoving(false),
        Transform::from_xyz(0.0, 0.0, 1.0).with_scale(Vec3::splat(4.0)),
        animation_indices,
        AnimationTimer(Timer::from_seconds(0.5, TimerMode::Repeating)),
        Velocity::default(),
        AccumulatedInput::default(),
                PhysicalTranslation::default(),
        PreviousPhysicalTranslation::default(),
    ));
}

fn enemy(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    wave: ResMut<WaveCount>, 
) {
    let texture = asset_server.load("maps/tilesets/pirate.png");
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(9), 3, 1, None, None);
    let texture_atlas_layout = texture_atlas_layouts.add(layout);
    let animation_indices = AnimationIndices { first: 0, last: 2 };
    let mut rng = rand::rng();

    for _ in 0..wave.0 {
        let random_x = rng.random_range(-1200.0..1200.0);
        let random_y = rng.random_range(-1200.0..1200.0);

        if ((random_x > 550.0 && random_x < 600.0) ||
            (random_x > -600.0 && random_x < -550.0)) &&
            ((random_y > 550.0 && random_y < 600.0) ||
            (random_y > -600.0 && random_y < -550.0)) {
            break;
        }

        commands.spawn((
            Sprite::from_atlas_image(
                texture.clone(),
                TextureAtlas {
                    layout: texture_atlas_layout.clone(),
                    index: animation_indices.first,
                },
            ),
            Name::new("Enemy"),
            Enemy,
            IsMoving(false),
            Transform::from_xyz(random_x, random_y, 1.0).with_scale(Vec3::splat(4.0)),
            animation_indices,
            AnimationTimer(Timer::from_seconds(0.5, TimerMode::Repeating)),
            Velocity::default(),
        ));
    }
}

fn enemy_movement(
    time: Res<Time>,
    player: Query<&Transform, (With<Player>, Without<Enemy>)>,
    mut query: Query<(&mut Velocity, &mut IsMoving, &mut Transform), With<Enemy>>,
) {
    if let Ok(player_transform) = player.single() {
        let player_pos = player_transform.translation;

        for (mut velocity, mut is_moving, mut transform) in query.iter_mut() {
            let direction = (player_pos - transform.translation).normalize_or_zero();
            let speed = 100.0;

            **velocity = direction * speed;
            transform.translation += **velocity * time.delta_secs();
            is_moving.0 = true;
        }
    }
}

fn animate_sprite_if_moving(
    time: Res<Time>,
    mut query: Query<(&AnimationIndices, &mut AnimationTimer, &mut Sprite, &IsMoving)>,
) {
    for (indices, mut timer, mut sprite, is_moving) in &mut query {
        if !is_moving.0 {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = indices.first;
            }
            timer.reset();
            continue;
        }

        timer.tick(time.delta());

        if timer.just_finished() {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = if atlas.index >= indices.last {
                    indices.first
                } else {
                    atlas.index + 1
                };
            }
        }
    }
}

fn reset_is_moving(mut query: Query<&mut IsMoving, With<Player>>) {
    for mut is_moving in query.iter_mut() {
        is_moving.0 = false;
    }
}

const CAMERA_DECAY_RATE: f32 = 4.;

fn update_camera(
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Player>)>,
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
    time: Res<Time>,
) {
    let Vec3 { x, y, .. } = player.translation;
    let direction = Vec3::new(x, y, camera.translation.z);

    camera
        .translation
        .smooth_nudge(&direction, CAMERA_DECAY_RATE, time.delta_secs());
}

fn handle_input(
    mut commands: Commands, 
    focused_windows: Query<(Entity, &Window)>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&mut AccumulatedInput, &mut Velocity, &mut IsMoving), With<Player>>,
    mut sprite_query: Query<(&mut Sprite, &Transform), With<Player>>,
    mut knife_query: Query<&mut PhysicalTranslation, With<Knife>>,
    mut facing: ResMut<Facing>,
) {
    const SPEED: f32 = 210.0;

    for (mut input, mut velocity, mut is_moving) in query.iter_mut() {
        if keyboard_input.pressed(KeyCode::KeyW) {
            input.y += 1.0;
            is_moving.0 = true;
        }
        if keyboard_input.pressed(KeyCode::KeyS) {
            input.y -= 1.0;
            is_moving.0 = true;
        }

        if keyboard_input.just_pressed(KeyCode::KeyA) {
            *facing = Facing::Left;

            if let Ok((mut sprite, _)) = sprite_query.single_mut() {
                sprite.flip_x = true;
            }
        }
        if keyboard_input.just_pressed(KeyCode::KeyD) {
            *facing = Facing::Right;

            if let Ok((mut sprite, _)) = sprite_query.single_mut() {
                sprite.flip_x = false;
            }
        }

        if keyboard_input.pressed(KeyCode::KeyA) {
            input.x -= 1.0;
            is_moving.0 = true;
        }
        if keyboard_input.pressed(KeyCode::KeyD) {
            input.x += 1.0;
            is_moving.0 = true;
        }

        for (window, focus) in focused_windows.iter() {
            if !focus.focused {
                continue;
            }

            if keyboard_input.pressed(KeyCode::Escape) {
                commands.entity(window).despawn();
            }
        }

        velocity.0 = input.extend(0.0).normalize_or_zero() * SPEED;
    }

    if let (Ok((_sprite, player_transform)), Ok(mut knife_translation)) =
        (sprite_query.single(), knife_query.single_mut())
    {
        let offset = match *facing {
            Facing::Left => -17.5,
            Facing::Right => 17.5,
        };

        knife_translation.x = player_transform.translation.x + offset;
        knife_translation.y = player_transform.translation.y - 12.5;
    }
}

fn advance_physics(
    fixed_time: Res<Time<Fixed>>,
    mut query: Query<(
        &mut PhysicalTranslation,
        &mut PreviousPhysicalTranslation,
        &mut AccumulatedInput,
        &Velocity,
    )>,
) {
    for (
        mut current_physical_translation,
        mut previous_physical_translation,
        mut input,
        velocity,
    ) in query.iter_mut()
    {
        previous_physical_translation.0 = current_physical_translation.0;
        current_physical_translation.0 += velocity.0 * fixed_time.delta_secs();

        input.0 = Vec2::ZERO;
    }
}

fn sync_physical_to_transform(
    mut query: Query<(&PhysicalTranslation, &mut Transform), With<Slash>>,
) {
    for (physical_translation, mut transform) in query.iter_mut() {
        transform.translation = physical_translation.0;
    }
}

fn sync_knife_physical_to_transform(
    mut query: Query<(&PhysicalTranslation, &mut Transform), With<Knife>>,
) {
    for (physical_translation, mut transform) in query.iter_mut() {
        transform.translation = physical_translation.0;
    }
}

fn interpolate_rendered_transform(
    fixed_time: Res<Time<Fixed>>,
    mut query: Query<(
        &mut Transform,
        &PhysicalTranslation,
        &PreviousPhysicalTranslation,
    )>,
) {
    for (mut transform, current_physical_translation, previous_physical_translation) in
        query.iter_mut()
    {
        let previous = previous_physical_translation.0;
        let current = current_physical_translation.0;
        let alpha = fixed_time.overstep_fraction();

        let rendered_translation = previous.lerp(current, alpha);
        transform.translation = rendered_translation;
    }
}