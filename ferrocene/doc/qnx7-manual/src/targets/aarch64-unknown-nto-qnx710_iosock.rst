.. SPDX-License-Identifier: MIT OR Apache-2.0
   SPDX-FileCopyrightText: The Ferrocene Developers

.. _aarch64-unknown-nto-qnx710_iosock:

:target:`aarch64-unknown-nto-qnx710_iosock`
===========================================

The ``aarch64-unknown-nto-qnx710_iosock`` Ferrocene target provides support for
QNX on ARMv8-A processors operating in AArch64 mode.

The difference between this target and ``aarch64-unknown-nto-qnx710`` is that
this target uses the io-sock network stack instead of the legacy io-pkt stack.

.. note::

    QNX SDP 7.1.0 only supports :ref:`x86_64-unknown-linux-gnu` and
    :ref:`x86_64-pc-windows-msvc` as host platforms.

    Currently, Ferrocene only qualifies cross compilation to this target from
    :ref:`x86_64-unknown-linux-gnu`. Cross-compilation from
    :ref:`x86_64-pc-windows-msvc` is experimental and cross-compilation from
    :ref:`aarch64-apple-darwin` is unsupported.

Prerequisites
-------------

This target requires `QNX Software Development Platform 7.1.0 (QNX SDP 7.1.0)
<https://blackberry.qnx.com/en/products/foundation-software/qnx-software-development-platform/sdp-7-1>`_
to be installed.

Typically this is done through `QNX Software Center
<https://www.qnx.com/download/group.html?programid=29178>`_.

Ferrocene is qualified using a specific version QNX SDP version. In safety
critical contexts you must ensure 7.1.0.00472T202006132107S (also known as
7.1 BuildID 472) is used.

.. code-block::

    QNX_VERSION="7.1.0.00472T202006132107S"

    qnx/qnxsoftwarecenter/qnxsoftwarecenter_clt \
        -installBaseline com.qnx.qnx710/$QNX_VERSION \
        -destination qnx/qnx710-472 \
        -cleanInstall

In an existing QNX 7.1.0 install you can check for the presence of the
``.packages/metadata/com.qnx.qnx710/7.1.0.00472T202006132107S/`` directory.

Ferrocene documents how our internal QNX toolchains are installed and
configured in :doc:`internal procedures (QNX) <internal-procedures:partners/qnx>`.
Your organizational and licensing needs may differ.

Note that your QNX image, also known as IFS, must contain the io-sock version of
networking libraries and utilities. In particular, it must include
`libsocket.so.4` instead of `libsocket.so.3` as Rust binaries will depend on the
more recent version of said library. Please consult the QNX documentation for
details on how to set up a io-sock compatible IFS.

Archives to install
-------------------

The following archives are needed when :doc:`installing <user-manual:rustc/install>` this
target as a cross-compilation target:

* ``rust-std-aarch64-unknown-nto-qnx710_iosock``

Required shell environment
--------------------------

To use the target, the following procedures must be undertaken in the shell
running the build.

You must ensure ``$HOME`` is set to a valid path, then source ``qnxsdp-env.sh``
from your QNX SDP 7.1.0 installation:

.. code-block::

    source $QNX_SDP_710_INSTALL/qnxsdp-env.sh


On :ref:`x86_64-pc-windows-msvc`, there exists a ``qnxsdp-env.bat`` if
required. Ferrocene is internally tested using ``bash.exe`` provided by
`Git for Windows <https://www.git-scm.com/download/win>`_.


Required compiler flags
-----------------------

To use the target, the following additional flags must be provided to
``rustc``:

* ``--target=aarch64-unknown-nto-qnx710_iosock``

.. _aarch64-ferrocene-nto-qnx710_iosock:
